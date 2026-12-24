// SPDX-License-Identifier: MIT
mod dmabuf;
mod engine;
mod fastrpc;
pub mod half;
mod model;
mod pool;
pub mod q4k;
pub mod q6k;
mod quant;
mod skel;
mod weights;

use std::ffi::{c_char, CStr};

#[no_mangle]
pub unsafe extern "C" fn omamobile_npu_try_mul_mat(
    wdata: *const u8, name: *const c_char, src_type: i32,
    n: i64, k: i64, row_stride: usize,
    src1: *const f32, t: i64, dst: *mut f32,
) -> i32 {
    if name.is_null() || n <= 0 || k <= 0 || t <= 0 { return -1; }
    let name = match CStr::from_ptr(name).to_str() { Ok(s) => s, Err(_) => return -1 };
    engine::try_mul_mat(wdata, name, src_type, n as usize, k as usize, row_stride,
                        src1, t as usize, dst)
}
