// SPDX-License-Identifier: MIT
use crate::ffi::{qurt_thread_create, qurt_thread_join, QurtThreadAttr};
use crate::mm_q4;
use crate::mm_q6;
use core::mem::MaybeUninit;

#[repr(C)]
pub struct ThreadArgs {
    pub w: *const u8,
    pub aw: *const u32,
    pub am: *const u32,
    pub rexp: *const i32,
    pub out: *mut f32,
    pub nrows: i32,
    pub kt: i32,
    pub ntok: i32,
    pub tid: i32,
    pub nthreads: i32,
    pub nblocks: i32,
}


const STACK_SIZE: usize = 131072;

#[repr(align(16))]
struct Stack(MaybeUninit<[u8; STACK_SIZE]>);

static mut STACKS: [Stack; 4] = [const { Stack(MaybeUninit::uninit()) }; 4];
static mut ARGS: [MaybeUninit<ThreadArgs>; 4] = [const { MaybeUninit::uninit() }; 4];

pub unsafe fn run(
    w: *const u8, aw: *const u32, am: *const u32, rexp: *const i32,
    nrows: i32, k: i32, ntok: i32, typ: i32, nthreads: i32, out: *mut f32,
) -> i32 {
    if nrows <= 0 || k <= 0 || (k & 31) != 0 || (nrows & 127) != 0 || (ntok & 1) != 0 { return -1; }
    let nthreads = if nthreads < 1 { 1 } else if nthreads > 4 { 4 } else { nthreads };
    let kt = k / 32;
    let qtype = typ & 1;
    let ngroups = nrows / 32;
    let nblocks = ngroups / 4;

    let mut tids = [0u32; 4];
    let mut attr = [QurtThreadAttr {
        name: [0; 16], tcb_partition: 0, stid: 0, priority: 254,
        flags: 0, bus_priority: 255, timetest_id: 0xfffe,
        stack_size: STACK_SIZE as u32, stack_addr: core::ptr::null_mut(),
        detach_state: 1, pad: 0,
    }; 4];

    let mut i = 0usize;
    while i < nthreads as usize {
        let a = &mut *args_ptr(i);
        a.w = w;
        a.aw = aw;
        a.am = am;
        a.rexp = rexp;
        a.out = out;
        a.nrows = nrows;
        a.kt = kt;
        a.ntok = ntok;
        a.tid = i as i32;
        a.nthreads = nthreads;
        a.nblocks = nblocks;
        let stack = stack_ptr(i);
        attr[i].stack_addr = stack;
        let tid = &mut tids[i];
        let entry: unsafe extern "C" fn(*mut u8) = if qtype == 0 { mm_q4::worker_q4 } else { mm_q6::worker_q6 };
        if qurt_thread_create(tid, &mut attr[i], entry, a as *mut ThreadArgs as *mut u8) != 0 {
            *tid = 0;
        }
        i += 1;
    }
    let mut j = 0usize;
    while j < nthreads as usize {
        if tids[j] != 0 {
            let mut status = 0i32;
            qurt_thread_join(tids[j], &mut status);
        }
        j += 1;
    }
    0
}

unsafe fn args_ptr(i: usize) -> *mut ThreadArgs {
    (core::ptr::addr_of_mut!(ARGS) as *mut MaybeUninit<ThreadArgs>).add(i) as *mut ThreadArgs
}

unsafe fn stack_ptr(i: usize) -> *mut u8 {
    (core::ptr::addr_of_mut!(STACKS) as *mut Stack).add(i) as *mut u8
}
