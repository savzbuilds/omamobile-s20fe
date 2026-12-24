// SPDX-License-Identifier: MIT
use crate::hvx::{self, V32};

pub unsafe fn hvx_copy(dst: *mut u8, src: *const u8, bytes: usize) {
    let n = bytes / 128;
    let mut i = 0usize;
    while i + 4 <= n {
        let v0 = hvx::load_aligned(src.add(i * 128) as *const V32);
        let v1 = hvx::load_aligned(src.add((i + 1) * 128) as *const V32);
        let v2 = hvx::load_aligned(src.add((i + 2) * 128) as *const V32);
        let v3 = hvx::load_aligned(src.add((i + 3) * 128) as *const V32);
        hvx::store_aligned(dst.add(i * 128) as *mut V32, v0);
        hvx::store_aligned(dst.add((i + 1) * 128) as *mut V32, v1);
        hvx::store_aligned(dst.add((i + 2) * 128) as *mut V32, v2);
        hvx::store_aligned(dst.add((i + 3) * 128) as *mut V32, v3);
        i += 4;
    }
    while i < n {
        let v = hvx::load_aligned(src.add(i * 128) as *const V32);
        hvx::store_aligned(dst.add(i * 128) as *mut V32, v);
        i += 1;
    }
    let mut j = n * 128;
    while j < bytes {
        *dst.add(j) = *src.add(j);
        j += 1;
    }
}
