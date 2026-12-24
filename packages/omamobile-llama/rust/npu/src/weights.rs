// SPDX-License-Identifier: MIT

const Q4_BLOCK: usize = 144;
const Q6_BLOCK: usize = 210;
const Q4_TILE: usize = 640;
const Q6_TILE: usize = 1152;

#[inline(always)]
fn rd_u32(p: *const u8) -> u32 {
    unsafe { (p as *const u32).read_unaligned() }
}
#[inline(always)]
fn wr_u32(p: *mut u8, v: u32) {
    unsafe { (p as *mut u32).write_unaligned(v) }
}

#[inline(always)]
fn scale_min_i(j: usize, sc: &[u8]) -> (u32, u32) {
    if j < 4 {
        ((sc[j] & 63) as u32, (sc[j + 4] & 63) as u32)
    } else {
        (((sc[j + 4] & 0x0f) | ((sc[j - 4] >> 6) << 4)) as u32,
         ((sc[j + 4] >> 4) | ((sc[j] >> 6) << 4)) as u32)
    }
}

// Half magnitude in fixed point at 2^-30: value = mant * 2^(shift - 30).
#[inline(always)]
fn half_abs_parts(bits: u16) -> (u32, u32) {
    let mag = (bits & 0x7fff) as u32;
    let exp = (mag >> 10) & 31;
    let mant = mag & 1023;
    if exp == 0 { (mant, 6) } else { (1024 + mant, exp + 5) }
}

#[inline(always)]
fn row_exp_from_max(maxf: u64) -> i32 {
    if maxf == 0 { return 0; }
    (63 - maxf.leading_zeros() as i32) - 39
}

#[inline(always)]
fn half_mul_max(bits: u16, mult: u32) -> u64 {
    if mult == 0 { return 0; }
    let (mant, shift) = half_abs_parts(bits);
    ((mant * mult) as u64) << shift
}

#[inline(always)]
fn round_scaled(bits: u16, mult: u32, er: i32, flip: bool) -> i32 {
    if mult == 0 { return 0; }
    let (mant, shift) = half_abs_parts(bits);
    let m = (mant * mult) as u64;
    let p = shift as i32 - 30 - er;
    let mag: u64 = if p >= 0 {
        if p >= 40 { 1u64 << 50 } else { m << p as u32 }
    } else {
        let sh = (-p) as u32;
        if sh >= 63 { 0 } else { (m + (1u64 << (sh - 1))) >> sh }
    };
    let q = if mag > 1_000_000 { 1_000_000 } else { mag as i32 };
    let neg = ((bits >> 15) != 0) ^ flip;
    if neg { -q } else { q }
}

#[inline(always)]
fn sign_neg(bits: u16, sc: i8) -> bool {
    if (bits & 0x7fff) == 0 || sc == 0 { return false; }
    ((bits >> 15) != 0) ^ (sc < 0)
}

#[inline(always)]
fn q4_meta(db: u16, mb: u16, sd: u32, sm: u32, er: i32) -> u32 {
    let sq = round_scaled(db, sd, er, false).clamp(0, 1023) as u32;
    let oq = round_scaled(mb, sm, er, true).clamp(-1023, 1023) as i16;
    sq | ((oq as u16 as u32) << 16)
}

#[inline(always)]
fn q6_meta(db_abs: u16, sc0: i8, sc1: i8, er: i32) -> u32 {
    let m0 = round_scaled(db_abs, sc0.unsigned_abs() as u32, er, false).clamp(0, 1023) as u32;
    let m1 = round_scaled(db_abs, sc1.unsigned_abs() as u32, er, false).clamp(0, 1023) as u32;
    m0 | (m1 << 16)
}

fn pack_q4_rowgroup(src: *const u8, n: usize, nb: usize, row_stride: usize, rg: usize,
                    dst: *mut u8, rexp: *mut i32) {
    let kt = nb * 8;
    let mut rows = [core::ptr::null::<u8>(); 32];
    let mut er_arr = [0i32; 32];
    for r in 0..32usize {
        let gr = rg * 32 + r;
        if gr < n {
            let row = unsafe { src.add(gr * row_stride) };
            rows[r] = row;
            let mut mx = 0u64;
            for b in 0..nb {
                let blk = unsafe { row.add(b * Q4_BLOCK) };
                let db = unsafe { (blk as *const u16).read_unaligned() };
                let mb = unsafe { (blk.add(2) as *const u16).read_unaligned() };
                let sc = unsafe { core::slice::from_raw_parts(blk.add(4), 12) };
                for s in 0..8 {
                    let (sd, sm) = scale_min_i(s, sc);
                    let vs = half_mul_max(db, sd);
                    let vo = half_mul_max(mb, sm);
                    if vs > mx { mx = vs; }
                    if vo > mx { mx = vo; }
                }
            }
            let e = row_exp_from_max(mx);
            er_arr[r] = e;
            unsafe { *rexp.add(gr) = e; }
        } else {
            unsafe { *rexp.add(gr) = 0; }
        }
    }
    let base = unsafe { dst.add(rg * kt * Q4_TILE) };
    for b in 0..nb {
        let block_tiles = b * 8;
        for r in 0..32usize {
            let row = rows[r];
            if row.is_null() {
                for s in 0..8usize {
                    let out = unsafe { base.add((block_tiles + s) * Q4_TILE) };
                    for i in 0..4usize { wr_u32(unsafe { out.add(i * 128 + r * 4) }, 0); }
                    wr_u32(unsafe { out.add(512 + r * 4) }, 0);
                }
                continue;
            }
            let blk = unsafe { row.add(b * Q4_BLOCK) };
            let db = unsafe { (blk as *const u16).read_unaligned() };
            let mb = unsafe { (blk.add(2) as *const u16).read_unaligned() };
            let sc = unsafe { core::slice::from_raw_parts(blk.add(4), 12) };
            let er = er_arr[r];
            let mut sp = 0usize;
            while sp < 4 {
                let s0 = sp * 2;
                let (sd0, sm0) = scale_min_i(s0, sc);
                let (sd1, sm1) = scale_min_i(s0 + 1, sc);
                let m0 = q4_meta(db, mb, sd0, sm0, er);
                let m1 = q4_meta(db, mb, sd1, sm1, er);
                let out0 = unsafe { base.add((block_tiles + s0) * Q4_TILE) };
                let out1 = unsafe { out0.add(Q4_TILE) };
                wr_u32(unsafe { out0.add(512 + r * 4) }, m0);
                wr_u32(unsafe { out1.add(512 + r * 4) }, m1);
                let qbytes = unsafe { blk.add(16 + sp * 32) };
                for i in 0..4usize {
                    let l = rd_u32(unsafe { qbytes.add(8 * i) });
                    let h = rd_u32(unsafe { qbytes.add(8 * i + 4) });
                    let w0 = (l & 0x0f0f_0f0f) | ((h & 0x0f0f_0f0f) << 4);
                    let w1 = ((l >> 4) & 0x0f0f_0f0f) | (h & 0xf0f0_f0f0);
                    wr_u32(unsafe { out0.add(i * 128 + r * 4) }, w0);
                    wr_u32(unsafe { out1.add(i * 128 + r * 4) }, w1);
                }
                sp += 1;
            }
        }
    }
}

fn pack_q6_rowgroup(src: *const u8, n: usize, nb: usize, row_stride: usize, rg: usize,
                    dst: *mut u8, rexp: *mut i32) {
    let kt = nb * 8;
    let mut rows = [core::ptr::null::<u8>(); 32];
    let mut er_arr = [0i32; 32];
    for r in 0..32usize {
        let gr = rg * 32 + r;
        if gr < n {
            let row = unsafe { src.add(gr * row_stride) };
            rows[r] = row;
            let mut mx = 0u64;
            for b in 0..nb {
                let blk = unsafe { row.add(b * Q6_BLOCK) };
                let db = unsafe { (blk.add(208) as *const u16).read_unaligned() };
                let sc = unsafe { core::slice::from_raw_parts(blk.add(192), 16) };
                for j in 0..16 {
                    let v = half_mul_max(db, (sc[j] as i8).unsigned_abs() as u32);
                    if v > mx { mx = v; }
                }
            }
            let e = row_exp_from_max(mx);
            er_arr[r] = e;
            unsafe { *rexp.add(gr) = e; }
        } else {
            unsafe { *rexp.add(gr) = 0; }
        }
    }
    let base = unsafe { dst.add(rg * kt * Q6_TILE) };
    for b in 0..nb {
        let block_tiles = b * 8;
        for r in 0..32usize {
            let row = rows[r];
            if row.is_null() {
                for s in 0..8usize {
                    let out = unsafe { base.add((block_tiles + s) * Q6_TILE) };
                    for g in 0..8usize { wr_u32(unsafe { out.add(g * 128 + r * 4) }, 0); }
                    wr_u32(unsafe { out.add(1024 + r * 4) }, 0);
                }
                continue;
            }
            let blk = unsafe { row.add(b * Q6_BLOCK) };
            let db = unsafe { (blk.add(208) as *const u16).read_unaligned() };
            let db_abs = db & 0x7fff;
            let sc = unsafe { core::slice::from_raw_parts(blk.add(192), 16) };
            let er = er_arr[r];
            let mut s = 0usize;
            while s < 8 {
                let sc0 = sc[2 * s] as i8;
                let sc1 = sc[2 * s + 1] as i8;
                let meta = q6_meta(db_abs, sc0, sc1, er);
                let out = unsafe { base.add((block_tiles + s) * Q6_TILE) };
                wr_u32(unsafe { out.add(1024 + r * 4) }, meta);
                let neg0 = sign_neg(db, sc0);
                let neg1 = sign_neg(db, sc1);
                let n_half = s / 4;
                let ss = s % 4;
                let q_shift = 2 * ss;
                let high = ss >= 2;
                let ql = unsafe { blk.add(n_half * 64 + if (ss & 1) != 0 { 32 } else { 0 }) };
                let qh = unsafe { blk.add(128 + n_half * 32) };
                let mut g = 0usize;
                while g < 8 {
                    let neg = if g < 4 { neg0 } else { neg1 };
                    let l4 = rd_u32(unsafe { ql.add(4 * g) });
                    let qh4 = rd_u32(unsafe { qh.add(4 * g) });
                    let nib = if high { (l4 >> 4) & 0x0f0f_0f0f } else { l4 & 0x0f0f_0f0f };
                    let q = nib | (((qh4 >> q_shift) & 0x0303_0303) << 4);
                    let w = if !neg {
                        q.wrapping_add(0x6060_6060) ^ 0x8080_8080
                    } else {
                        let zero = ((q.wrapping_sub(0x0101_0101)) & !q & 0x8080_8080) >> 7;
                        let qa = q | (zero & 0x0101_0101);
                        (0xa0a0_a0a0u32.wrapping_sub(qa)) ^ 0x8080_8080
                    };
                    wr_u32(unsafe { out.add(g * 128 + r * 4) }, w);
                    g += 1;
                }
                s += 1;
            }
        }
    }
}

pub unsafe fn pack_tensor(
    src: *const u8, typ: i32, n: usize, k: usize, row_stride: usize,
    dst_w: *mut u8, w_bytes: usize, rexp: *mut i32,
) -> Result<(), String> {
    if src.is_null() || dst_w.is_null() || rexp.is_null() { return Err("null buffer".into()); }
    if k == 0 || k % 256 != 0 || n == 0 { return Err("bad shape".into()); }
    let (block, tile) = match typ { 12 => (Q4_BLOCK, Q4_TILE), 14 => (Q6_BLOCK, Q6_TILE), _ => return Err("bad type".into()) };
    let nb = k / 256;
    let kt = k / 32;
    if row_stride != nb * block { return Err(format!("row stride {row_stride} != {}", nb * block)); }
    let npad = (n + 127) & !127usize;
    let ngroups = npad / 32;
    let need = ngroups * kt * tile;
    if w_bytes < need { return Err("weight buffer too small".into()); }
    let nth = crate::pool::threads();
    let nth = if ngroups < 8 { 1 } else { nth.min(ngroups) };
    let src_addr = src as usize;
    let dst_addr = dst_w as usize;
    let re_addr = rexp as usize;
    if nth == 1 {
        let mut rg = 0usize;
        while rg < ngroups {
            if typ == 12 {
                pack_q4_rowgroup(src_addr as *const u8, n, nb, row_stride, rg, dst_addr as *mut u8, re_addr as *mut i32);
            } else {
                pack_q6_rowgroup(src_addr as *const u8, n, nb, row_stride, rg, dst_addr as *mut u8, re_addr as *mut i32);
            }
            rg += 1;
        }
        return Ok(());
    }
    let per = (ngroups + nth - 1) / nth;
    let work = |t: usize| {
        let r0 = t * per;
        let r1 = (r0 + per).min(ngroups);
        for rg in r0..r1 {
            if typ == 12 {
                pack_q4_rowgroup(src_addr as *const u8, n, nb, row_stride, rg, dst_addr as *mut u8, re_addr as *mut i32);
            } else {
                pack_q6_rowgroup(src_addr as *const u8, n, nb, row_stride, rg, dst_addr as *mut u8, re_addr as *mut i32);
            }
        }
    };
    crate::pool::run(nth, &work);
    Ok(())
}
