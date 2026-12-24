// SPDX-License-Identifier: MIT
use crate::dmabuf::{self, DmaBuf};
use crate::quant;
use crate::skel::NpuSkel;
use crate::weights;
use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

// FastRPC CDSP fd mappings fail above 8 MiB (ENOMEM from map_create); row
// chunks keep every fd buffer under that limit.
const MAP_MAX: usize = 8 * 1024 * 1024 - 4096;

struct Engine {
    skel: Option<NpuSkel>,
    heap_fd: Option<i32>,
    aw: Option<DmaBuf>,
    am: Option<DmaBuf>,
    w: Option<DmaBuf>,
    rexp: Option<DmaBuf>,
    w2: Option<DmaBuf>,
    rexp2: Option<DmaBuf>,
    out: Option<DmaBuf>,
    failed: HashSet<String>,
    dead: bool,
}

static ENGINE: OnceLock<Mutex<Engine>> = OnceLock::new();

fn engine() -> &'static Mutex<Engine> {
    ENGINE.get_or_init(|| Mutex::new(Engine {
        skel: None, heap_fd: None, aw: None, am: None, w: None, rexp: None,
        w2: None, rexp2: None, out: None,
        failed: HashSet::new(), dead: false,
    }))
}

fn ensure(buf: &mut Option<DmaBuf>, heap_fd: i32, len: usize) -> bool {
    if buf.as_ref().map_or(false, |b| b.len >= len) { return true; }
    match DmaBuf::alloc(heap_fd, len) {
        Some(b) => { *buf = Some(b); true }
        None => false,
    }
}

fn init(e: &mut Engine) -> bool {
    if e.dead { return false; }
    if e.skel.is_none() {
        match NpuSkel::open() {
            Ok(s) => e.skel = Some(s),
            Err(msg) => {
                if std::env::var_os("OMAMOBILE_NPU_LOG").is_some() { eprintln!("npu: {msg}"); }
                e.dead = true;
                return false;
            }
        }
    }
    if e.heap_fd.is_none() {
        match dmabuf::open_heap() {
            Some(fd) => e.heap_fd = Some(fd),
            None => { e.dead = true; return false; }
        }
    }
    true
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn try_mul_mat(
    wdata: *const u8, name: &str, src_type: i32,
    n: usize, k: usize, row_stride: usize,
    src1: *const f32, t: usize, dst: *mut f32,
) -> i32 {
    if src1.is_null() || dst.is_null() { return -1; }
    if (src_type != 12 && src_type != 14) || t < 2 || k == 0 || k % 256 != 0 || n == 0 { return -1; }
    if n < 1024 { return -1; }
    let npad = (n + 127) & !127usize;
    let tpad = (t + 1) & !1usize;
    let kt = k / 32;
    let tile = if src_type == 12 { 640usize } else { 1152usize };
    let rg_bytes = kt * tile;
    let weight_rows = (MAP_MAX / rg_bytes) * 32;
    let out_rows = (MAP_MAX / 4) / tpad;
    let mut chunk = weight_rows.min(out_rows) & !127usize;
    if chunk < 128 { return -1; }
    if chunk > npad { chunk = npad; }
    let aw_bytes = kt * tpad * 32;
    let am_bytes = (tpad + (tpad / 2) * kt * 4) * 4;
    if aw_bytes > MAP_MAX || am_bytes > MAP_MAX { return -1; }
    let out_bytes = tpad * chunk * 4;
    let w_bytes = (chunk / 32) * rg_bytes;
    let re_bytes = chunk * 4;
    match tpad.checked_mul(chunk) { Some(v) if v < usize::MAX / 4 => {}, _ => return -1 }
    let log = std::env::var_os("OMAMOBILE_NPU_LOG").is_some();
    let mut guard = match engine().lock() { Ok(g) => g, Err(_) => return -1 };
    let e = &mut *guard;
    if !init(e) || e.failed.contains(name) { return -1; }
    let (src_ptr, rs) = if crate::model::available() {
        match crate::model::tensor(name) {
            Some((p, typ, mn, mk, rs)) if typ == src_type && mn == n && mk == k => (p, rs),
            _ => { return -1; }
        }
    } else if std::env::var_os("OMAMOBILE_NPU_RAW").is_some() {
        if wdata.is_null() { return -1; }
        (wdata, row_stride)
    } else {
        return -1;
    };
    let heap = e.heap_fd.unwrap();
    let ok = ensure(&mut e.aw, heap, aw_bytes) && ensure(&mut e.am, heap, am_bytes)
        && ensure(&mut e.w, heap, w_bytes) && ensure(&mut e.rexp, heap, re_bytes)
        && ensure(&mut e.w2, heap, w_bytes) && ensure(&mut e.rexp2, heap, re_bytes)
        && ensure(&mut e.out, heap, out_bytes);
    if !ok {
        if log { eprintln!("npu: skip {name}: dma-buf alloc failed"); }
        e.failed.insert(name.to_string());
        return -1;
    }
    let tq = std::time::Instant::now();
    {
        let aw = e.aw.as_mut().unwrap();
        let am = e.am.as_mut().unwrap();
        let am_words = std::slice::from_raw_parts_mut(am.va as *mut u32, am.len / 4);
        let aw_slice = std::slice::from_raw_parts_mut(aw.va, aw.len);
        if let Err(msg) = quant::quantize_into(src1, k, t, aw_slice, am_words) {
            if log { eprintln!("npu: skip {name}: {msg}"); }
            return -1;
        }
    }
    let dq = tq.elapsed().as_secs_f64();
    dmabuf::cache_civac(e.aw.as_ref().unwrap().va, aw_bytes);
    dmabuf::cache_civac(e.am.as_ref().unwrap().va, am_bytes);
    let mut dp = 0.0f64;
    let mut di = 0.0f64;
    let mut dc = 0.0f64;
    let mut row0 = 0usize;
    let mut cpad = chunk.min(npad);
    let mut real_rows = if row0 < n { (n - row0).min(cpad) } else { 0 };
    let mut cw_bytes = (cpad / 32) * rg_bytes;
    let mut cre_bytes = cpad * 4;
    let mut cout_bytes = tpad * cpad * 4;
    let mut use_b = false;
    let qtype_base = if src_type == 12 { 0 } else { 1 };
    let tp0 = std::time::Instant::now();
    if real_rows == 0 || weights::pack_tensor(
        src_ptr, src_type, real_rows, k, rs,
        e.w.as_ref().unwrap().va, cw_bytes, e.rexp.as_ref().unwrap().va as *mut i32).is_err() {
        if log { eprintln!("npu: skip {name}: pack failed"); }
        e.failed.insert(name.to_string());
        return -1;
    }
    dp += tp0.elapsed().as_secs_f64();
    loop {
        let next_row = row0 + cpad;
        let has_next = next_row < npad;
        let next_cpad = if has_next { chunk.min(npad - next_row) } else { 0 };
        let next_real = if has_next && next_row < n { (n - next_row).min(next_cpad) } else { 0 };
        let next_cw = if has_next { (next_cpad / 32) * rg_bytes } else { 0 };
        let next_cre = next_cpad * 4;
        let next_cout = tpad * next_cpad * 4;
        let mut pack_handle = None;
        if has_next && next_real > 0 {
            let dst_addr = if use_b {
                e.w.as_ref().unwrap().va as usize
            } else {
                e.w2.as_ref().unwrap().va as usize
            };
            let re_addr = if use_b {
                e.rexp.as_ref().unwrap().va as usize
            } else {
                e.rexp2.as_ref().unwrap().va as usize
            };
            let src_addr = src_ptr.add(next_row * rs) as usize;
            pack_handle = Some(std::thread::spawn(move || -> (Result<(), String>, f64) {
                let tp = std::time::Instant::now();
                let r = unsafe {
                    weights::pack_tensor(src_addr as *const u8, src_type, next_real, k, rs,
                        dst_addr as *mut u8, next_cw, re_addr as *mut i32)
                };
                (r, tp.elapsed().as_secs_f64())
            }));
        }
        let (res, dti) = {
            let (w_cur, re_cur) = if use_b {
                (e.w2.as_ref().unwrap(), e.rexp2.as_ref().unwrap())
            } else {
                (e.w.as_ref().unwrap(), e.rexp.as_ref().unwrap())
            };
            dmabuf::cache_civac(w_cur.va, cw_bytes);
            dmabuf::cache_civac(re_cur.va, cre_bytes);
            let ti = std::time::Instant::now();
            let res = e.skel.as_ref().unwrap().mm(core::ptr::null_mut(), 0,
                cpad as i32, k as i32, tpad as i32, qtype_base, 4,
                e.aw.as_ref().unwrap(), e.am.as_ref().unwrap(),
                w_cur, re_cur, e.out.as_ref().unwrap(),
                aw_bytes, am_bytes, cw_bytes, cre_bytes, cout_bytes);
            (res, ti.elapsed().as_secs_f64())
        };
        di += dti;
        if let Some(h) = pack_handle {
            match h.join() {
                Ok((Ok(()), secs)) => dp += secs,
                Ok((Err(msg), _)) => {
                    if log { eprintln!("npu: skip {name}: pack failed ({msg})"); }
                    e.failed.insert(name.to_string());
                    return -1;
                }
                Err(_) => {
                    if log { eprintln!("npu: skip {name}: pack thread panicked"); }
                    e.failed.insert(name.to_string());
                    return -1;
                }
            }
        }
        if res != 0 {
            if log { eprintln!("npu: invoke failed {name}: res={res}"); }
            return -1;
        }
        let tc = std::time::Instant::now();
        {
            let out = e.out.as_ref().unwrap();
            dmabuf::cache_civac(out.va, cout_bytes);
            let mut tt = 0usize;
            while tt < t {
                std::ptr::copy_nonoverlapping(
                    out.va.add(tt * cpad * 4) as *const f32,
                    dst.add(tt * n + row0), real_rows);
                tt += 1;
            }
        }
        dc += tc.elapsed().as_secs_f64();
        if !has_next { break; }
        row0 = next_row;
        cpad = next_cpad;
        real_rows = next_real;
        cw_bytes = next_cw;
        cre_bytes = next_cre;
        cout_bytes = next_cout;
        use_b = !use_b;
    }
    if log {
        eprintln!("npu: {} N={} K={} T={} chunk={} pack={:.2}ms quant={:.2}ms npu={:.2}ms copy={:.2}ms",
                  name, n, k, t, chunk, dp * 1e3, dq * 1e3, di * 1e3, dc * 1e3);
    }
    0
}
