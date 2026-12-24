// SPDX-License-Identifier: MIT
use crate::dmabuf::DmaBuf;
use crate::fastrpc::{mk_args, sc, Skel};

pub struct NpuSkel {
    pub inner: Skel,
}

impl NpuSkel {
    pub fn open() -> Result<NpuSkel, String> {
        let fd: i32 = std::env::var("HEXAGONRPC_FD")
            .map_err(|_| "HEXAGONRPC_FD not set".to_string())?
            .parse().map_err(|_| "bad HEXAGONRPC_FD".to_string())?;
        let inner = Skel::open_uri(fd, "file:///libomamobile_npu.so?npu_skel_invoke")?;
        Ok(NpuSkel { inner })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn mm(
        &self, rowexp: *mut u8, rowexp_len: usize,
        nrows: i32, k: i32, ntok: i32, typ: i32, nthreads: i32,
        aw: &DmaBuf, am: &DmaBuf, w: &DmaBuf, rexp: &DmaBuf, out: &DmaBuf,
        aw_len: usize, am_len: usize, w_len: usize, rexp_len: usize, out_len: usize,
    ) -> i64 {
        let mut prim = [
            11u32, 0, 0, nrows as u32, k as u32, ntok as u32, typ as u32,
            nthreads as u32, aw_len as u32, am_len as u32,
        ];
        let _ = (rowexp, rowexp_len);
        let mut res = [0u64];
        let mut args = [
            mk_args(prim.as_mut_ptr() as *mut u8, 40, -1),
            mk_args(aw.va, aw_len, aw.fd),
            mk_args(am.va, am_len, am.fd),
            mk_args(w.va, w_len, w.fd),
            mk_args(rexp.va, rexp_len, rexp.fd),
            mk_args(res.as_mut_ptr() as *mut u8, 8, -1),
            mk_args(out.va, out_len, out.fd),
        ];
        let r = self.inner.invoke(sc(0, 5, 2), &mut args);
        if r != 0 { return -1000000 + r as i64; }
        res[0] as i64
    }
}
