// SPDX-License-Identifier: MIT

use std::ffi::{c_int, c_ulong, c_void, CString};

#[repr(C)]
struct HeapAlloc {
    len: u64,
    fd: u32,
    fd_flags: u32,
    heap_flags: u64,
}

const DMA_HEAP_IOCTL_ALLOC: c_ulong = 0xc018_4800;

extern "C" {
    fn ioctl(fd: c_int, req: c_ulong, ...) -> c_int;
    fn open(path: *const std::ffi::c_char, flags: c_int, ...) -> c_int;
    fn close(fd: c_int) -> c_int;
    fn mmap(addr: *mut c_void, len: usize, prot: c_int, flags: c_int, fd: c_int, off: i64) -> *mut c_void;
    fn munmap(addr: *mut c_void, len: usize) -> c_int;
}

pub struct DmaBuf {
    pub fd: i32,
    pub va: *mut u8,
    pub len: usize,
}

impl DmaBuf {
    pub fn alloc(heap_fd: i32, len: usize) -> Option<DmaBuf> {
        let mut al = HeapAlloc { len: len as u64, fd: 0, fd_flags: 2 | 0o2000000, heap_flags: 0 };
        unsafe {
            if ioctl(heap_fd, DMA_HEAP_IOCTL_ALLOC, &mut al as *mut HeapAlloc) != 0 { return None; }
            let va = mmap(std::ptr::null_mut(), len, 3, 1, al.fd as c_int, 0);
            if va as isize == -1 { close(al.fd as c_int); return None; }
            Some(DmaBuf { fd: al.fd as i32, va: va as *mut u8, len })
        }
    }
}

impl Drop for DmaBuf {
    fn drop(&mut self) {
        unsafe { munmap(self.va as *mut c_void, self.len); close(self.fd); }
    }
}

pub fn open_heap() -> Option<i32> {
    let p = CString::new("/dev/dma_heap/system").ok()?;
    let fd = unsafe { open(p.as_ptr(), 2) };
    if fd < 0 { None } else { Some(fd) }
}

pub fn cache_civac(p: *mut u8, len: usize) {
    let mut i = 0usize;
    while i < len {
        let a = p as usize + i;
        unsafe { core::arch::asm!("dc civac, {0}", in(reg) a, options(readonly, nostack)); }
        i += 64;
    }
    unsafe { core::arch::asm!("dsb sy", options(nostack)); }
}


unsafe impl Send for DmaBuf {}

