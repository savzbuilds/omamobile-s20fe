// SPDX-License-Identifier: MIT
use std::collections::HashMap;
use std::ffi::{c_int, c_void};
use std::os::fd::AsRawFd;
use std::sync::OnceLock;

struct Mapping {
    base: *const u8,
    len: usize,
    data_start: u64,
    tensors: HashMap<String, TensorInfo>,
}

unsafe impl Send for Mapping {}
unsafe impl Sync for Mapping {}

struct TensorInfo {
    dims: Vec<u64>,
    typ: u32,
    off: u64,
}

static MAP: OnceLock<Option<Mapping>> = OnceLock::new();

extern "C" {
    fn mmap(addr: *mut c_void, len: usize, prot: c_int, flags: c_int, fd: c_int, off: i64) -> *mut c_void;
}

fn rd_u32(b: &[u8], p: &mut usize) -> u32 { let v = u32::from_le_bytes(b[*p..*p+4].try_into().unwrap()); *p += 4; v }
fn rd_u64(b: &[u8], p: &mut usize) -> u64 { let v = u64::from_le_bytes(b[*p..*p+8].try_into().unwrap()); *p += 8; v }
fn rd_str(b: &[u8], p: &mut usize) -> String {
    let n = rd_u64(b, p) as usize;
    let s = String::from_utf8_lossy(&b[*p..*p+n]).into_owned();
    *p += n;
    s
}
fn skip_val(b: &[u8], p: &mut usize, t: u32) {
    match t {
        0 | 1 | 7 => *p += 1,
        2 | 3 => *p += 2,
        4 | 5 | 6 => *p += 4,
        8 => { let n = rd_u64(b, p) as usize; *p += n; }
        9 => { let et = rd_u32(b, p); let n = rd_u64(b, p); for _ in 0..n { skip_val(b, p, et); } }
        10 | 11 | 12 => *p += 8,
        _ => panic!("bad gguf type"),
    }
}

fn model_path() -> Option<String> {
    if let Ok(p) = std::env::var("OMAMOBILE_NPU_MODEL") {
        if !p.is_empty() { return Some(p); }
    }
    let cmd = std::fs::read("/proc/self/cmdline").ok()?;
    let args: Vec<&[u8]> = cmd.split(|&b| b == 0).filter(|a| !a.is_empty()).collect();
    let mut i = 0usize;
    while i < args.len() {
        let s = std::str::from_utf8(args[i]).ok()?;
        if s == "-m" || s == "--model" {
            if i + 1 < args.len() { return Some(String::from_utf8_lossy(args[i + 1]).into_owned()); }
        } else if let Some(rest) = s.strip_prefix("--model=") {
            return Some(rest.to_string());
        }
        i += 1;
    }
    None
}

fn load() -> Option<Mapping> {
    let path = model_path()?;
    let file = std::fs::File::open(&path).ok()?;
    let meta = file.metadata().ok()?;
    let len = meta.len() as usize;
    if len < 32 { return None; }
    let base = unsafe {
        mmap(std::ptr::null_mut(), len, 1, 2, file.as_raw_fd(), 0)
    };
    if base as isize == -1 || base.is_null() { return None; }
    use std::io::{Read, Seek, SeekFrom};
    let mut f = file;
    let mut hdr = [0u8; 16];
    f.read_exact(&mut hdr).ok()?;
    if &hdr[0..4] != b"GGUF" { return None; }
    let nt = u64::from_le_bytes(hdr[8..16].try_into().unwrap());
    let mut buf = vec![0u8; 16 * 1024 * 1024];
    f.seek(SeekFrom::Start(16)).ok()?;
    let nread = f.read(&mut buf).ok()?;
    buf.truncate(nread);
    let b = &buf[..];
    let mut p = 0usize;
    let nkv = rd_u64(b, &mut p);
    let mut align = 32u64;
    for _ in 0..nkv {
        let key = rd_str(b, &mut p);
        let t = rd_u32(b, &mut p);
        if key == "general.alignment" && t == 4 {
            align = rd_u32(b, &mut p) as u64;
        } else {
            skip_val(b, &mut p, t);
        }
    }
    let mut tensors = HashMap::new();
    for _ in 0..nt {
        let name = rd_str(b, &mut p);
        let nd = rd_u32(b, &mut p) as usize;
        let mut dims = Vec::with_capacity(nd);
        for _ in 0..nd { dims.push(rd_u64(b, &mut p)); }
        let typ = rd_u32(b, &mut p);
        let off = rd_u64(b, &mut p);
        tensors.insert(name, TensorInfo { dims, typ, off });
    }
    let pos = 16u64 + p as u64;
    let data_start = (pos + align - 1) & !(align - 1);
    Some(Mapping { base: base as *const u8, len, data_start, tensors })
}

fn map() -> Option<&'static Mapping> {
    MAP.get_or_init(load).as_ref()
}

pub fn available() -> bool {
    map().is_some()
}

pub fn tensor(name: &str) -> Option<(*const u8, i32, usize, usize, usize)> {
    let m = map()?;
    let t = m.tensors.get(name)?;
    if t.dims.len() < 2 { return None; }
    let k = t.dims[0] as usize;
    let n = t.dims[1] as usize;
    let typ = t.typ as i32;
    let block = match typ { 12 => 144usize, 14 => 210usize, _ => return None };
    if k == 0 || k % 256 != 0 || n == 0 { return None; }
    let row_stride = (k / 256) * block;
    let start = (m.data_start + t.off) as usize;
    let bytes = n.checked_mul(row_stride)?;
    if start.checked_add(bytes)? > m.len { return None; }
    let ptr = unsafe { m.base.add(start) };
    Some((ptr, typ, n, k, row_stride))
}


