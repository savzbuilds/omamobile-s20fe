// SPDX-License-Identifier: MIT
#![no_std]
#![feature(repr_simd, link_llvm_intrinsics, simd_ffi, asm_experimental_arch)]
#![allow(improper_ctypes, internal_features)]

mod cmd;
mod copy;
mod ffi;
mod hvx;
mod mm;
mod mm_common;
mod mm_q4;
mod mm_q6;

use core::panic::PanicInfo;
use ffi::RemoteArg;

#[no_mangle]
pub unsafe extern "C" fn npu_skel_invoke(sc: u32, pra: *mut RemoteArg) -> i32 {
    if pra.is_null() { return -1; }
    let nin = ((sc >> 16) & 0xff) as usize;
    cmd::dispatch(sc, pra, nin)
}

#[panic_handler]
fn panic(_: &PanicInfo) -> ! { loop {} }
