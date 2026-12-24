// SPDX-License-Identifier: MIT
use std::ffi::{c_char, c_int, c_ulong, c_void, CString};

#[repr(C)]
pub struct InvokeArgs {
    ptr: u64,
    length: u64,
    fd: i32,
    attr: u32,
}
#[repr(C)]
struct Invoke {
    handle: u32,
    sc: u32,
    args: u64,
}

const FASTRPC_IOCTL_INVOKE: c_ulong = 0xc010_5203;
const RTLD_NOW: c_int = 2;

extern "C" {
    fn ioctl(fd: c_int, req: c_ulong, ...) -> c_int;
    fn dlopen(name: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
}
type OpenFn = unsafe extern "C" fn(c_int, *const c_char, *mut u32, usize, *mut c_char) -> c_int;
type CloseFn = unsafe extern "C" fn(c_int, u32);

pub struct Skel {
    fd: i32,
    handle: u32,
    close_fn: CloseFn,
}

impl Skel {
    pub fn open_uri(fd: i32, uri: &str) -> Result<Skel, String> {
        unsafe {
            let lib = dlopen(b"libhexagonrpc.so\0".as_ptr() as *const c_char, RTLD_NOW);
            if lib.is_null() { return Err("dlopen libhexagonrpc failed".into()); }
            let open_sym = dlsym(lib, b"hexagonrpc_open\0".as_ptr() as *const c_char);
            let close_sym = dlsym(lib, b"hexagonrpc_close\0".as_ptr() as *const c_char);
            if open_sym.is_null() || close_sym.is_null() { return Err("dlsym failed".into()); }
            let open_fn: OpenFn = std::mem::transmute(open_sym);
            let close_fn: CloseFn = std::mem::transmute(close_sym);
            let c_uri = CString::new(uri).unwrap();
            let mut h = 0u32;
            let mut err = [0 as c_char; 256];
            let r = open_fn(fd, c_uri.as_ptr(), &mut h, 256, err.as_mut_ptr());
            if r != 0 { return Err("hexagonrpc_open failed".into()); }
            Ok(Skel { fd, handle: h, close_fn })
        }
    }

    pub fn invoke(&self, sc: u32, args: &mut [InvokeArgs]) -> i32 {
        let mut inv = Invoke { handle: self.handle, sc, args: args.as_mut_ptr() as u64 };
        unsafe { ioctl(self.fd, FASTRPC_IOCTL_INVOKE, &mut inv as *mut Invoke) }
    }
}

impl Drop for Skel {
    fn drop(&mut self) {
        unsafe { (self.close_fn)(self.fd, self.handle); }
    }
}

pub fn mk_args(ptr: *mut u8, len: usize, fd: i32) -> InvokeArgs {
    InvokeArgs { ptr: ptr as u64, length: len as u64, fd, attr: 0 }
}

pub fn sc(method: u32, nin: u32, nout: u32) -> u32 {
    (method << 24) | (nin << 16) | (nout << 8)
}
