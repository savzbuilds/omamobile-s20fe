// SPDX-License-Identifier: MIT
pub const F_SHIFT: i32 = 4;

#[cfg(target_arch = "aarch64")]
use core::arch::aarch64::*;

#[inline(always)]
fn exp_scale_p(amax: f32) -> i32 {
    if amax == 0.0 { return 0; }
    let t = amax / 127.0;
    let bits = t.to_bits();
    let e = ((bits >> 23) & 0xff) as i32 - 127;
    e + if (bits & 0x007f_ffff) != 0 { 1 } else { 0 }
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn quant_tile32(src: *const f32, dst: *mut u8) -> (i32, i32) {
    let x0 = vld1q_f32(src);
    let x1 = vld1q_f32(src.add(4));
    let x2 = vld1q_f32(src.add(8));
    let x3 = vld1q_f32(src.add(12));
    let x4 = vld1q_f32(src.add(16));
    let x5 = vld1q_f32(src.add(20));
    let x6 = vld1q_f32(src.add(24));
    let x7 = vld1q_f32(src.add(28));
    let m01 = vmaxq_f32(vabsq_f32(x0), vabsq_f32(x1));
    let m23 = vmaxq_f32(vabsq_f32(x2), vabsq_f32(x3));
    let m45 = vmaxq_f32(vabsq_f32(x4), vabsq_f32(x5));
    let m67 = vmaxq_f32(vabsq_f32(x6), vabsq_f32(x7));
    let mm = vmaxq_f32(vmaxq_f32(m01, m23), vmaxq_f32(m45, m67));
    let amax = vmaxvq_f32(mm);
    let p = exp_scale_p(amax);
    let inv = vdupq_n_f32(1.0 / f32::from_bits(((p + 127) as u32) << 23));
    let lo = vdupq_n_s32(-127);
    let hi = vdupq_n_s32(127);
    let q0 = vminq_s32(vmaxq_s32(vcvtaq_s32_f32(vmulq_f32(x0, inv)), lo), hi);
    let q1 = vminq_s32(vmaxq_s32(vcvtaq_s32_f32(vmulq_f32(x1, inv)), lo), hi);
    let q2 = vminq_s32(vmaxq_s32(vcvtaq_s32_f32(vmulq_f32(x2, inv)), lo), hi);
    let q3 = vminq_s32(vmaxq_s32(vcvtaq_s32_f32(vmulq_f32(x3, inv)), lo), hi);
    let q4 = vminq_s32(vmaxq_s32(vcvtaq_s32_f32(vmulq_f32(x4, inv)), lo), hi);
    let q5 = vminq_s32(vmaxq_s32(vcvtaq_s32_f32(vmulq_f32(x5, inv)), lo), hi);
    let q6 = vminq_s32(vmaxq_s32(vcvtaq_s32_f32(vmulq_f32(x6, inv)), lo), hi);
    let q7 = vminq_s32(vmaxq_s32(vcvtaq_s32_f32(vmulq_f32(x7, inv)), lo), hi);
    let h0 = vcombine_s16(vqmovn_s32(q0), vqmovn_s32(q1));
    let h1 = vcombine_s16(vqmovn_s32(q2), vqmovn_s32(q3));
    let h2 = vcombine_s16(vqmovn_s32(q4), vqmovn_s32(q5));
    let h3 = vcombine_s16(vqmovn_s32(q6), vqmovn_s32(q7));
    let b0 = vcombine_s8(vqmovn_s16(h0), vqmovn_s16(h1));
    let b1 = vcombine_s8(vqmovn_s16(h2), vqmovn_s16(h3));
    vst1q_s8(dst as *mut i8, b0);
    vst1q_s8(dst.add(16) as *mut i8, b1);
    let s01 = vaddq_s32(q0, q1);
    let s23 = vaddq_s32(q2, q3);
    let s45 = vaddq_s32(q4, q5);
    let s67 = vaddq_s32(q6, q7);
    let sum = vaddvq_s32(vaddq_s32(vaddq_s32(s01, s23), vaddq_s32(s45, s67)));
    (p, sum)
}

fn quant_token_into(src: *const f32, kt: usize, dst: *mut u8, p: &mut [i32], s: &mut [i32]) {
    let mut p_ref = i32::MIN;
    for tile in 0..kt {
        let (pt, su) = {
            #[cfg(target_arch = "aarch64")]
            unsafe { quant_tile32(src.add(tile * 32), dst.add(tile * 64)) }
            #[cfg(not(target_arch = "aarch64"))]
            { let _ = (src, tile, dst); (0, 0) }
        };
        p[tile] = pt;
        s[tile] = su;
        if pt > p_ref { p_ref = pt; }
    }
    p[kt] = p_ref;
}

pub fn quantize_into(
    src: *const f32, k: usize, tokens: usize, aw: &mut [u8], am: &mut [u32],
) -> Result<usize, String> {
    if k == 0 || k % 32 != 0 || src.is_null() { return Err("bad activation".into()); }
    let kt = k / 32;
    let tpad = (tokens + 1) & !1usize;
    let pairs = tpad / 2;
    if aw.len() < tpad * k || am.len() < tpad + pairs * kt * 4 { return Err("activation buffer too small".into()); }
    #[cfg(not(target_arch = "aarch64"))]
    return Err("unsupported arch".into());
    #[cfg(target_arch = "aarch64")]
    {
        let nth = if pairs < 8 { 1 } else { crate::pool::threads() };
        let aw_addr = aw.as_mut_ptr() as usize;
        let am_addr = am.as_mut_ptr() as usize;
        let w = kt * 64; // bytes per pair in aw
        let total = pairs;
        let per = (total + nth - 1) / nth;
        let src_addr = src as usize;
        let process = move |p0: usize, p1: usize| {
            let mut pbuf0 = vec![0i32; kt + 1];
            let mut sbuf0 = vec![0i32; kt];
            let mut pbuf1 = vec![0i32; kt + 1];
            let mut sbuf1 = vec![0i32; kt];
            for pair in p0..p1 {
                let t0 = pair * 2;
                for j in 0..2usize {
                    let tok = t0 + j;
                    let (pb, sb) = if j == 0 { (&mut pbuf0, &mut sbuf0) } else { (&mut pbuf1, &mut sbuf1) };
                    let dst = unsafe { (aw_addr as *mut u8).add(pair * w + j * 32) };
                    if tok >= tokens {
                        for tile in 0..kt {
                            pb[tile] = 0; sb[tile] = 0;
                            unsafe { core::ptr::write_bytes(dst.add(tile * 64), 0, 32); }
                        }
                        pb[kt] = 0;
                    } else {
                        let sptr = unsafe { (src_addr as *const f32).add(tok * k) };
                        quant_token_into(sptr, kt, dst, pb, sb);
                    }
                }
                let am_words = unsafe { core::slice::from_raw_parts_mut(am_addr as *mut u32, am.len()) };
                am_words[t0] = (pbuf0[kt] + F_SHIFT) as u32;
                am_words[t0 + 1] = (pbuf1[kt] + F_SHIFT) as u32;
                for tile in 0..kt {
                    let base = tpad + (pair * kt + tile) * 4;
                    let sh0 = (F_SHIFT + pbuf0[kt] - pbuf0[tile]).min(31);
                    let sh1 = (F_SHIFT + pbuf1[kt] - pbuf1[tile]).min(31);
                    am_words[base] = sh0 as u32;
                    am_words[base + 1] = sbuf0[tile] as u32;
                    am_words[base + 2] = sh1 as u32;
                    am_words[base + 3] = sbuf1[tile] as u32;
                }
            }
        };
        if nth == 1 {
            process(0, total);
        } else {
            let work = |i: usize| {
                let a = i * per;
                let b = (a + per).min(total);
                if a < b { process(a, b); }
            };
            crate::pool::run(nth, &work);
        }
        Ok(tpad)
    }
}
