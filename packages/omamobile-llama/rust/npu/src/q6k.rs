// SPDX-License-Identifier: MIT
use crate::half::half_to_f32;
use crate::q4k::{exp_for_row, round_half};

pub const BLOCK: usize = 210;
pub const QK: usize = 256;

#[inline]
fn scale_at(row: &[u8], b: usize, idx: usize) -> f32 {
    let blk = &row[b * BLOCK..(b + 1) * BLOCK];
    let d = half_to_f32(u16::from_le_bytes([blk[208], blk[209]]));
    let s = blk[192 + idx] as i8 as f32;
    d * s
}

pub fn row_exp(row: &[u8], nblocks: usize) -> i32 {
    let mut mx = 0.0f32;
    let mut b = 0usize;
    while b < nblocks {
        let blk = &row[b * BLOCK..(b + 1) * BLOCK];
        let d = half_to_f32(u16::from_le_bytes([blk[208], blk[209]]));
        let mut j = 0usize;
        while j < 16 {
            let s = blk[192 + j] as i8 as f32;
            let v = (d * s).abs();
            if v > mx { mx = v; }
            j += 1;
        }
        b += 1;
    }
    exp_for_row(mx)
}

#[inline]
pub fn q_at(row: &[u8], kk: usize) -> u8 {
    let b = kk / 256;
    let pos = kk % 256;
    let n = pos / 128;
    let p = pos % 128;
    let blk = &row[b * BLOCK..(b + 1) * BLOCK];
    let ql = 0usize + n * 64;
    let qh = 128 + n * 32;
    if p < 32 {
        (blk[ql + p] & 0x0f) | (((blk[qh + p] >> 0) & 3) << 4)
    } else if p < 64 {
        let l = p - 32;
        (blk[ql + l + 32] & 0x0f) | (((blk[qh + l] >> 2) & 3) << 4)
    } else if p < 96 {
        let l = p - 64;
        (blk[ql + l] >> 4) | (((blk[qh + l] >> 4) & 3) << 4)
    } else {
        let l = p - 96;
        (blk[ql + l + 32] >> 4) | (((blk[qh + l] >> 6) & 3) << 4)
    }
}

pub fn scales_for_tile(row: &[u8], t: usize) -> (f32, f32) {
    let b = t / 8;
    let sb = t % 8;
    (scale_at(row, b, sb * 2), scale_at(row, b, sb * 2 + 1))
}

#[inline]
pub fn signed_byte(q: u8, scale: f32) -> u8 {
    let qs = q as i32 - 32;
    let z = if scale < 0.0 { -qs } else { qs };
    (z.clamp(-32, 31) as i8) as u8
}

pub fn meta_pair(s0: f32, s1: f32, erexp: i32) -> u32 {
    let fac = 2f32.powi(-erexp);
    let a = round_half(s0.abs() * fac).clamp(0, 1023) as u32;
    let b = round_half(s1.abs() * fac).clamp(0, 1023) as u32;
    a | (b << 16)
}
