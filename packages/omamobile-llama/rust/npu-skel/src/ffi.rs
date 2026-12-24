// SPDX-License-Identifier: MIT
use crate::hvx::V32;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct RemoteArg {
    pub pv: *mut u8,
    pub nlen: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct QurtThreadAttr {
    pub name: [u8; 16],
    pub tcb_partition: u8,
    pub stid: u8,
    pub priority: u16,
    pub flags: u8,
    pub bus_priority: u8,
    pub timetest_id: u16,
    pub stack_size: u32,
    pub stack_addr: *mut u8,
    pub detach_state: u16,
    pub pad: u16,
}

extern "C" {
    pub fn malloc(size: usize) -> *mut u8;
    pub fn free(p: *mut u8);
    pub fn qurt_thread_create(
        tid: *mut u32,
        attr: *mut QurtThreadAttr,
        entry: unsafe extern "C" fn(*mut u8),
        arg: *mut u8,
    ) -> i32;
    pub fn qurt_thread_join(tid: u32, status: *mut i32) -> i32;
    pub fn qurt_thread_stop();

    #[link_name = "llvm.hexagon.V6.vrmpybusv.acc.128B"]
    pub fn vrmpy_ub_vb_acc(acc: V32, a: V32, b: V32) -> V32;
    #[link_name = "llvm.hexagon.V6.vrmpybv.acc.128B"]
    pub fn vrmpy_b_vb_acc(acc: V32, a: V32, b: V32) -> V32;
    #[link_name = "llvm.hexagon.V6.vmpyiewuh.128B"]
    pub fn vmpyie(a: V32, b: V32) -> V32;
    #[link_name = "llvm.hexagon.V6.vmpyiewh.acc.128B"]
    pub fn vmpyieacc(acc: V32, a: V32, b: V32) -> V32;
    #[link_name = "llvm.hexagon.V6.vmpyiewuh.acc.128B"]
    pub fn vmpyieacc_uh(acc: V32, a: V32, b: V32) -> V32;
    #[link_name = "llvm.hexagon.V6.vmpyiowh.128B"]
    pub fn vmpyio(a: V32, b: V32) -> V32;
    #[link_name = "llvm.hexagon.V6.vasrw.acc.128B"]
    pub fn vasracc(acc: V32, a: V32, sh: i32) -> V32;
    #[link_name = "llvm.hexagon.V6.vasrw.128B"]
    pub fn vasr(a: V32, sh: i32) -> V32;
    #[link_name = "llvm.hexagon.V6.vaslw.128B"]
    pub fn vasl(a: V32, sh: i32) -> V32;
    #[link_name = "llvm.hexagon.V6.vand.128B"]
    pub fn vand(a: V32, b: V32) -> V32;
    #[link_name = "llvm.hexagon.V6.vor.128B"]
    pub fn vor(a: V32, b: V32) -> V32;
    #[link_name = "llvm.hexagon.V6.vxor.128B"]
    pub fn vxor(a: V32, b: V32) -> V32;
    #[link_name = "llvm.hexagon.V6.vaddw.128B"]
    pub fn vaddw(a: V32, b: V32) -> V32;
    #[link_name = "llvm.hexagon.V6.vlsrb.128B"]
    pub fn vlsrb(a: V32, sh: i32) -> V32;
    #[link_name = "llvm.hexagon.V6.vdelta.128B"]
    pub fn vdelta(a: V32, ctrl: V32) -> V32;
    #[link_name = "llvm.hexagon.V6.vror.128B"]
    pub fn vror(a: V32, sh: i32) -> V32;
    #[link_name = "llvm.hexagon.V6.lvsplatw.128B"]
    pub fn vsplat(a: i32) -> V32;
    #[link_name = "llvm.hexagon.V6.lvsplatb.128B"]
    pub fn vsplat_b(a: i32) -> V32;
    #[link_name = "llvm.hexagon.V6.vabsw.128B"]
    pub fn vabsw(a: V32) -> V32;
    #[link_name = "llvm.hexagon.V6.vcl0w.128B"]
    pub fn vcl0w(a: V32) -> V32;
    #[link_name = "llvm.hexagon.V6.vsubw.128B"]
    pub fn vsubw(a: V32, b: V32) -> V32;
    #[link_name = "llvm.hexagon.V6.vmaxw.128B"]
    pub fn vmaxw(a: V32, b: V32) -> V32;
    #[link_name = "llvm.hexagon.V6.vminw.128B"]
    pub fn vminw(a: V32, b: V32) -> V32;
    #[link_name = "llvm.hexagon.V6.vaslwv.128B"]
    pub fn vaslwv(a: V32, b: V32) -> V32;
    #[link_name = "llvm.hexagon.V6.vlsrwv.128B"]
    pub fn vlsrwv(a: V32, b: V32) -> V32;
    #[link_name = "llvm.hexagon.Y2.dccleaninva"]
    pub fn dccleaninva(p: *mut u8);
    #[link_name = "llvm.hexagon.Y2.dcfetch"]
    pub fn dcfetch(p: *mut u8);
}

pub const MASK0F: i32 = 0x0f0f_0f0f;
pub const MASKF0: i32 = 0x0f0f_0f10u32.wrapping_neg() as i32;
