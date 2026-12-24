// SPDX-License-Identifier: MIT
use crate::half::half_to_f32;

pub const BLOCK: usize = 144;
pub const QK: usize = 256;

#[inline]
fn scale_min(j: usize, sc: &[u8]) -> (f32, f32) {
    let (d, m) = if j < 4 {
        (sc[j] & 63, sc[j + 4] & 63)
    } else {
        ((sc[j + 4] & 0x0f) | ((sc[j - 4] >> 6) << 4),
         (sc[j + 4] >> 4) | ((sc[j] >> 6) << 4))
    };
    (d as f32, m as f32)
}

pub fn round_half(x: f32) -> i32 {
    if x >= 0.0 { (x + 0.5).floor() as i32 } else { -((-x + 0.5).floor() as i32) }
}

pub fn exp_for_row(maxabs: f32) -> i32 {
    if maxabs <= 0.0 { return 0; }
    (maxabs.log2().floor() as i32) - 9
}

pub fn row_exp(row: &[u8], nblocks: usize) -> i32 {
    let mut mx = 0.0f32;
    let mut b = 0usize;
    while b < nblocks {
        let blk = &row[b * BLOCK..(b + 1) * BLOCK];
        let d = half_to_f32(u16::from_le_bytes([blk[0], blk[1]]));
        let dmin = half_to_f32(u16::from_le_bytes([blk[2], blk[3]]));
        let sc = &blk[4..16];
        let mut j = 0usize;
        while j < 8 {
            let (s, m) = scale_min(j, sc);
            let vs = (d * s).abs();
            let vo = (dmin * m).abs();
            if vs > mx { mx = vs; }
            if vo > mx { mx = vo; }
            j += 1;
        }
        b += 1;
    }
    exp_for_row(mx)
}

#[inline]
pub fn subblock(bytes: &[u8], t: usize) -> (f32, f32) {
    let b = t / 8;
    let sb = t % 8;
    let blk = &bytes[b * BLOCK..(b + 1) * BLOCK];
    let d = half_to_f32(u16::from_le_bytes([blk[0], blk[1]]));
    let dmin = half_to_f32(u16::from_le_bytes([blk[2], blk[3]]));
    let (sc, mn) = scale_min(sb, &blk[4..16]);
    (d * sc, -(dmin * mn))
}

#[inline]
pub fn q_at(row: &[u8], kk: usize) -> u8 {
    let t = kk / 32;
    let kl = kk % 32;
    let b = t / 8;
    let sb = t % 8;
    let blk = &row[b * BLOCK..(b + 1) * BLOCK];
    let i = sb / 2;
    let byte = blk[16 + i * 32 + kl];
    if (sb & 1) == 0 { byte & 0xf } else { byte >> 4 }
}

pub fn pack_meta(row: &[u8], t: usize, erexp: i32) -> u32 {
    let (s, o) = subblock(row, t);
    let fac = 2f32.powi(-erexp);
    let sq = round_half(s * fac).clamp(0, 1023) as u16;
    let oq = round_half(o * fac).clamp(-1023, 1023) as i16;
    (sq as u32) | ((oq as u16 as u32) << 16)
}
