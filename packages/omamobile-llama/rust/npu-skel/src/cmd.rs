// SPDX-License-Identifier: MIT
use crate::copy::hvx_copy;
use crate::ffi::{free, malloc, RemoteArg};
use crate::mm;

#[inline(always)]
unsafe fn prim_u32(pra: *mut RemoteArg, off: usize) -> u32 {
    *((*pra.add(0)).pv as *mut u32).add(off)
}

#[inline(always)]
unsafe fn out_u64(pra: *mut RemoteArg, nin: usize) -> *mut u64 {
    (*pra.add(nin)).pv as *mut u64
}

pub unsafe fn dispatch(_sc: u32, pra: *mut RemoteArg, nin: usize) -> i32 {
    let prim = (*pra).pv as *mut u32;
    let out = out_u64(pra, nin);
    let cmd = *prim;
    match cmd {
        0 => {
            // alloc: [cmd, size] -> ptr
            let size = *prim.add(1) as usize;
            let raw = malloc(size + 256);
            if raw.is_null() { *out = 0; return 0; }
            let aligned = ((raw as usize + 127) & !127usize) as *mut u8;
            *((aligned as *mut u32).offset(-1)) = raw as u32;
            *out = aligned as u64;
        }
        1 => {
            // copy: [cmd, dst, bytes], in-seq at pra[1]
            let dst = *prim.add(1) as *mut u8;
            let bytes = *prim.add(2) as usize;
            let src = (*pra.add(1)).pv;
            hvx_copy(dst, src, bytes);
            *out = 0;
        }
        2 => {
            // sum: [cmd, n], in-seq at pra[1]
            let n = *prim.add(1) as usize;
            let src = (*pra.add(1)).pv as *const i32;
            let mut s: i64 = 0;
            let mut i = 0usize;
            while i < n { s += *src.add(i) as i64; i += 1; }
            *out = s as u64;
        }
        10 | 11 => {
            // mm: [cmd, wptr, rowexp, nrows_pad, k, ntok_pad, typ, nthreads, aw_len, am_len]
            // cmd10 inputs: pra1=act_words, pra2=act_meta, wptr is a DSP heap pointer.
            // cmd11 inputs: pra1=act_words, pra2=act_meta, pra3=weights (raw fd arg).
            let wptr = *prim.add(1) as u32;
            let rowexp = *prim.add(2) as u32;
            let nrows_pad = *prim.add(3) as i32;
            let k = *prim.add(4) as i32;
            let ntok_pad = *prim.add(5) as i32;
            let typ = *prim.add(6) as i32;
            let nthreads = *prim.add(7) as i32;
            let aw_src = (*pra.add(1)).pv as *const u8;
            let am_src = (*pra.add(2)).pv as *const u8;
            let (wsrc, rexp_src) = if cmd == 11 {
                ((*pra.add(3)).pv as *const u8, (*pra.add(4)).pv as *const i32)
            } else {
                (wptr as *const u8, rowexp as *const i32)
            };
            let outbuf = (*pra.add(nin + 1)).pv as *mut f32;
            *out = mm::run(wsrc, aw_src as *const u32, am_src as *const u32, rexp_src, nrows_pad, k, ntok_pad, typ, nthreads, outbuf) as u64;
        }
        99 => {
            let p = *prim.add(1) as *mut u8;
            if !p.is_null() {
                let raw = *((p as *mut u32).offset(-1)) as *mut u8;
                free(raw);
            }
        }
        _ => { *out = u64::MAX; }
    }
    0
}
