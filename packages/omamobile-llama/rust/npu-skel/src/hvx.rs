// SPDX-License-Identifier: MIT
#[repr(simd)]
#[derive(Clone, Copy)]
pub struct V32(pub [i32; 32]);

#[repr(C, align(128))]
#[derive(Clone, Copy)]
pub struct AlignedV32(pub [i32; 32]);

impl V32 {
    #[inline(always)]
    pub fn zero() -> Self {
        unsafe { crate::ffi::vsplat(0) }
    }
    #[inline(always)]
    pub fn splat(x: i32) -> Self {
        unsafe { crate::ffi::vsplat(x) }
    }
}

#[inline(always)]
pub unsafe fn load_aligned(p: *const V32) -> V32 {
    let a = core::ptr::read(p as *const AlignedV32);
    core::mem::transmute(a)
}

#[inline(always)]
pub unsafe fn store_aligned(p: *mut V32, v: V32) {
    let a: AlignedV32 = core::mem::transmute(v);
    core::ptr::write(p as *mut AlignedV32, a);
}

#[inline(always)]
pub unsafe fn store_unaligned(p: *mut V32, v: V32) {
    core::ptr::write_unaligned(p, v);
}

#[inline(always)]
pub fn flush_lines(p: *mut u8, bytes: usize) {
    let mut i = 0usize;
    while i < bytes {
        unsafe { crate::ffi::dccleaninva(p.add(i)); }
        i += 64;
    }
}

#[inline(always)]
pub fn sync() {
    unsafe { core::arch::asm!("syncht"); }
}
