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

pub unsafe extern "C" fn worker_q6(argp: *mut u8) {
    let arg = &*(argp as *const ThreadArgs);
    let kt = arg.kt;
    let ntok = arg.ntok;
    let nrows = arg.nrows as usize;
    let npairs = ntok / 2;
    let cpt = (npairs + arg.nthreads - 1) / arg.nthreads;
    let c0 = arg.tid * cpt;
    let c1 = if c0 + cpt < npairs { c0 + cpt } else { npairs };
    let chunk = 16i32;
    let rg_stride = kt as usize * 1152;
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
                    let off = t as usize * 1152;
                    let mut o = 0usize;
                    while o < 1152 {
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
                    let vp0 = wp0.add(t as usize * 9);
                    let vp1 = wp1.add(t as usize * 9);
                    let vp2 = wp2.add(t as usize * 9);
                    let vp3 = wp3.add(t as usize * 9);
                    let avp = arg.aw.add(((ch * kt + t) as usize) * 16);
                    let mut l00 = V32::zero(); let mut l01 = V32::zero();
                    let mut l10 = V32::zero(); let mut l11 = V32::zero();
                    let mut l20 = V32::zero(); let mut l21 = V32::zero();
                    let mut l30 = V32::zero(); let mut l31 = V32::zero();
                    let mut h00 = V32::zero(); let mut h01 = V32::zero();
                    let mut h10 = V32::zero(); let mut h11 = V32::zero();
                    let mut h20 = V32::zero(); let mut h21 = V32::zero();
                    let mut h30 = V32::zero(); let mut h31 = V32::zero();
                    let mut g = 0usize;
                    while g < 4 {
                        let x0 = V32::splat(*avp.add(g) as i32);
                        let x1 = V32::splat(*avp.add(8 + g) as i32);
                        let w0 = load_vec(vp0, g); l00 = vrmpy_b_vb_acc(l00, w0, x0); l01 = vrmpy_b_vb_acc(l01, w0, x1);
                        let w1 = load_vec(vp1, g); l10 = vrmpy_b_vb_acc(l10, w1, x0); l11 = vrmpy_b_vb_acc(l11, w1, x1);
                        let w2 = load_vec(vp2, g); l20 = vrmpy_b_vb_acc(l20, w2, x0); l21 = vrmpy_b_vb_acc(l21, w2, x1);
                        let w3 = load_vec(vp3, g); l30 = vrmpy_b_vb_acc(l30, w3, x0); l31 = vrmpy_b_vb_acc(l31, w3, x1);
                        g += 1;
                    }
                    while g < 8 {
                        let x0 = V32::splat(*avp.add(g) as i32);
                        let x1 = V32::splat(*avp.add(8 + g) as i32);
                        let w0 = load_vec(vp0, g); h00 = vrmpy_b_vb_acc(h00, w0, x0); h01 = vrmpy_b_vb_acc(h01, w0, x1);
                        let w1 = load_vec(vp1, g); h10 = vrmpy_b_vb_acc(h10, w1, x0); h11 = vrmpy_b_vb_acc(h11, w1, x1);
                        let w2 = load_vec(vp2, g); h20 = vrmpy_b_vb_acc(h20, w2, x0); h21 = vrmpy_b_vb_acc(h21, w2, x1);
                        let w3 = load_vec(vp3, g); h30 = vrmpy_b_vb_acc(h30, w3, x0); h31 = vrmpy_b_vb_acc(h31, w3, x1);
                        g += 1;
                    }
                    let mt = arg.am.add(ntok as usize + (((ch * kt + t) * 4) as usize));
                    let sh0 = *mt; let sh1 = *mt.add(2);
                    let m0 = load_vec(vp0, 8);
                    let m1 = load_vec(vp1, 8);
                    let m2 = load_vec(vp2, 8);
                    let m3 = load_vec(vp3, 8);
                    a00 = scale_q6(a00, l00, h00, m0, sh0);
                    a01 = scale_q6(a01, l01, h01, m0, sh1);
                    a10 = scale_q6(a10, l10, h10, m1, sh0);
                    a11 = scale_q6(a11, l11, h11, m1, sh1);
                    a20 = scale_q6(a20, l20, h20, m2, sh0);
                    a21 = scale_q6(a21, l21, h21, m2, sh1);
                    a30 = scale_q6(a30, l30, h30, m3, sh0);
                    a31 = scale_q6(a31, l31, h31, m3, sh1);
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
