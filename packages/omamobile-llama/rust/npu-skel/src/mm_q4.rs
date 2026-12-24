// SPDX-License-Identifier: MIT
use crate::ffi::*;
use crate::hvx::{self, V32};
use crate::mm::ThreadArgs;
use crate::mm_common::*;

#[inline(always)]
unsafe fn pf_chunk_act(arg: &ThreadArgs, ch: i32, kc: i32, kend: i32) {
    let kt = arg.kt;
    let ntok = arg.ntok;
    let aw = arg.aw.add((ch * kt) as usize * 16);
    let am = arg.am.add(ntok as usize + (ch * kt) as usize * 4);
    let mut t = kc;
    while t < kend {
        dcfetch(aw.add(t as usize * 16) as *mut u8);
        t += 1;
    }
    let mut t = kc;
    while t < kend {
        dcfetch(am.add(t as usize * 4) as *mut u8);
        t += 4;
    }
}

#[inline(always)]
unsafe fn load_a(p: *mut f32) -> V32 { hvx::load_aligned(p as *const V32) }

#[inline(always)]
unsafe fn store_a(p: *mut f32, v: V32) { hvx::store_aligned(p as *mut V32, v) }

pub unsafe extern "C" fn worker_q4(argp: *mut u8) {
    let arg = &*(argp as *const ThreadArgs);
    let kt = arg.kt;
    let ntok = arg.ntok;
    let nrows = arg.nrows as usize;
    let npairs = ntok / 2;
    let cpt = (npairs + arg.nthreads - 1) / arg.nthreads;
    let c0 = arg.tid * cpt;
    let c1 = if c0 + cpt < npairs { c0 + cpt } else { npairs };
    let chunk = 16i32;
    let rg_stride = kt as usize * 640;
    let mask = V32::splat(0x0f0f_0f0f);
    let mut kc = 0i32;
    while kc < kt {
        let kend = if kc + chunk < kt { kc + chunk } else { kt };
        let mut b = 0i32;
        while b < arg.nblocks {
        let rg0 = b * 4;
        let wp0 = arg.w.add((rg0 + 0) as usize * rg_stride) as *const V32;
        let wp1 = arg.w.add((rg0 + 1) as usize * rg_stride) as *const V32;
        let wp2 = arg.w.add((rg0 + 2) as usize * rg_stride) as *const V32;
        let wp3 = arg.w.add((rg0 + 3) as usize * rg_stride) as *const V32;
        let re0 = arg.rexp.add((rg0 + 0) as usize * 32);
        let re1 = arg.rexp.add((rg0 + 1) as usize * 32);
        let re2 = arg.rexp.add((rg0 + 2) as usize * 32);
        let re3 = arg.rexp.add((rg0 + 3) as usize * 32);
            {
                let mut t = kc;
                while t < kend {
                    let off = t as usize * 640;
                    let mut o = 0usize;
                    while o < 640 {
                        dcfetch((wp0 as *const u8).add(off + o) as *mut u8);
                        dcfetch((wp1 as *const u8).add(off + o) as *mut u8);
                        dcfetch((wp2 as *const u8).add(off + o) as *mut u8);
                        dcfetch((wp3 as *const u8).add(off + o) as *mut u8);
                        o += 128;
                    }
                    t += 1;
                }
            }
            let mut ch = c0;
            while ch < c1 {
                pf_chunk_act(arg, ch, kc, kend);
                let t0 = ch * 2;
                let p0 = arg.out.add((t0 as usize) * nrows + (rg0 as usize + 0) * 32);
                let p1 = arg.out.add((t0 as usize) * nrows + (rg0 as usize + 1) * 32);
                let p2 = arg.out.add((t0 as usize) * nrows + (rg0 as usize + 2) * 32);
                let p3 = arg.out.add((t0 as usize) * nrows + (rg0 as usize + 3) * 32);
                let q0 = p0.add(nrows);
                let q1 = p1.add(nrows);
                let q2 = p2.add(nrows);
                let q3 = p3.add(nrows);
                let (mut a00, mut a01, mut a10, mut a11, mut a20, mut a21, mut a30, mut a31) =
                    if kc == 0 {
                        (V32::zero(), V32::zero(), V32::zero(), V32::zero(),
                         V32::zero(), V32::zero(), V32::zero(), V32::zero())
                    } else {
                        (load_a(p0), load_a(q0), load_a(p1), load_a(q1),
                         load_a(p2), load_a(q2), load_a(p3), load_a(q3))
                    };
                let mut t = kc;
                while t < kend {
                    let vp0 = wp0.add(t as usize * 5);
                    let vp1 = wp1.add(t as usize * 5);
                    let vp2 = wp2.add(t as usize * 5);
                    let vp3 = wp3.add(t as usize * 5);
                    let avp = arg.aw.add(((ch * kt + t) as usize) * 16);
                    let mut d00 = V32::zero(); let mut d01 = V32::zero();
                    let mut d10 = V32::zero(); let mut d11 = V32::zero();
                    let mut d20 = V32::zero(); let mut d21 = V32::zero();
                    let mut d30 = V32::zero(); let mut d31 = V32::zero();
                    let mut i = 0usize;
                    while i < 4 {
                        let ap = avp.add(i * 2);
                        let x0lo = V32::splat(*ap as i32);
                        let x0hi = V32::splat(*ap.add(1) as i32);
                        let x1lo = V32::splat(*ap.add(8) as i32);
                        let x1hi = V32::splat(*ap.add(9) as i32);
                        {
                            let s = load_vec(vp0, i);
                            let lo = vand(s, mask); let hi = vlsrb(s, 4);
                            d00 = vrmpy_ub_vb_acc(d00, lo, x0lo); d00 = vrmpy_ub_vb_acc(d00, hi, x0hi);
                            d01 = vrmpy_ub_vb_acc(d01, lo, x1lo); d01 = vrmpy_ub_vb_acc(d01, hi, x1hi);
                        }
                        {
                            let s = load_vec(vp1, i);
                            let lo = vand(s, mask); let hi = vlsrb(s, 4);
                            d10 = vrmpy_ub_vb_acc(d10, lo, x0lo); d10 = vrmpy_ub_vb_acc(d10, hi, x0hi);
                            d11 = vrmpy_ub_vb_acc(d11, lo, x1lo); d11 = vrmpy_ub_vb_acc(d11, hi, x1hi);
                        }
                        {
                            let s = load_vec(vp2, i);
                            let lo = vand(s, mask); let hi = vlsrb(s, 4);
                            d20 = vrmpy_ub_vb_acc(d20, lo, x0lo); d20 = vrmpy_ub_vb_acc(d20, hi, x0hi);
                            d21 = vrmpy_ub_vb_acc(d21, lo, x1lo); d21 = vrmpy_ub_vb_acc(d21, hi, x1hi);
                        }
                        {
                            let s = load_vec(vp3, i);
                            let lo = vand(s, mask); let hi = vlsrb(s, 4);
                            d30 = vrmpy_ub_vb_acc(d30, lo, x0lo); d30 = vrmpy_ub_vb_acc(d30, hi, x0hi);
                            d31 = vrmpy_ub_vb_acc(d31, lo, x1lo); d31 = vrmpy_ub_vb_acc(d31, hi, x1hi);
                        }
                        i += 1;
                    }
                    let mt = arg.am.add(ntok as usize + (((ch * kt + t) * 4) as usize));
                    let sh0 = *mt; let sh1 = *mt.add(2);
                    let vsx0 = V32::splat(*mt.add(1) as i32);
                    let vsx1 = V32::splat(*mt.add(3) as i32);
                    {
                        let meta = load_vec(vp0, 4);
                        a00 = scale_q4(a00, d00, meta, vsx0, sh0);
                        a01 = scale_q4(a01, d01, meta, vsx1, sh1);
                    }
                    {
                        let meta = load_vec(vp1, 4);
                        a10 = scale_q4(a10, d10, meta, vsx0, sh0);
                        a11 = scale_q4(a11, d11, meta, vsx1, sh1);
                    }
                    {
                        let meta = load_vec(vp2, 4);
                        a20 = scale_q4(a20, d20, meta, vsx0, sh0);
                        a21 = scale_q4(a21, d21, meta, vsx1, sh1);
                    }
                    {
                        let meta = load_vec(vp3, 4);
                        a30 = scale_q4(a30, d30, meta, vsx0, sh0);
                        a31 = scale_q4(a31, d31, meta, vsx1, sh1);
                    }
                    t += 1;
                }
                let te0 = *arg.am.add(t0 as usize) as i32;
                let te1 = *arg.am.add((t0 + 1) as usize) as i32;
                if kend >= kt {
                    store_row32(a00, re0, te0, p0);
                    store_row32(a10, re1, te0, p1);
                    store_row32(a20, re2, te0, p2);
                    store_row32(a30, re3, te0, p3);
                    store_row32(a01, re0, te1, q0);
                    store_row32(a11, re1, te1, q1);
                    store_row32(a21, re2, te1, q2);
                    store_row32(a31, re3, te1, q3);
                } else {
                    store_a(p0, a00); store_a(q0, a01);
                    store_a(p1, a10); store_a(q1, a11);
                    store_a(p2, a20); store_a(q2, a21);
                    store_a(p3, a30); store_a(q3, a31);
                }
                ch += 1;
            }
            b += 1;
        }
        kc = kend;
    }
    hvx::sync();
    qurt_thread_stop();
}
