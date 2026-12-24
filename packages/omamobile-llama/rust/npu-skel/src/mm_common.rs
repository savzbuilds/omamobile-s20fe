// SPDX-License-Identifier: MIT
use crate::ffi::*;
use crate::hvx::{self, V32};

#[inline(always)]
pub unsafe fn scale_q4(acc: V32, dot: V32, meta: V32, vsx: V32, sh: u32) -> V32 {
    let t = vmpyio(vsx, meta);
    let t = vmpyieacc_uh(t, dot, meta);
    vasracc(acc, t, sh as i32)
}

#[inline(always)]
pub unsafe fn scale_q6(acc: V32, lo: V32, hi: V32, meta: V32, sh: u32) -> V32 {
    let t = vmpyio(hi, meta);
    let t = vmpyieacc_uh(t, lo, meta);
    vasracc(acc, t, sh as i32)
}

#[inline(always)]
pub unsafe fn store_row32(acc: V32, rexp: *const i32, tokexp: i32, outp: *mut f32) {
    let rv = hvx::load_aligned(rexp as *const V32);
    let e = vaddw(rv, V32::splat(tokexp));
    let sign = vand(acc, V32::splat(i32::MIN));
    let abs = vabsw(acc);
    let lz = vcl0w(abs);
    let c8 = V32::splat(8);
    let t = vsubw(lz, c8);
    let sl = vmaxw(t, V32::zero());
    let sr = vmaxw(vsubw(c8, lz), V32::zero());
    let left = vaslwv(abs, sl);
    let right = vlsrwv(abs, sr);
    let rmask = vasr(t, 31);
    let nleft = vand(left, vxor(rmask, V32::splat(-1)));
    let norm = vor(nleft, vand(right, rmask));
    let exp = vasl(vsubw(vaddw(e, V32::splat(158)), lz), 23);
    let mant = vand(norm, V32::splat(0x007f_ffff));
    let bits = vor(sign, vor(exp, mant));
    let negabs = vsubw(V32::zero(), abs);
    let nzmask = vasr(vor(abs, negabs), 31);
    let bits = vand(bits, nzmask);
    hvx::store_aligned(outp as *mut V32, bits);
    let b = outp as *mut u8;
    dccleaninva(b);
    dccleaninva(b.add(64));
}

#[inline(always)]
pub unsafe fn load_tile(base: *const u8, tile_bytes: usize, t: i32) -> *const V32 {
    base.add(t as usize * tile_bytes) as *const V32
}

#[inline(always)]
pub unsafe fn load_vec(p: *const V32, idx: usize) -> V32 {
    hvx::load_aligned(p.add(idx))
}


