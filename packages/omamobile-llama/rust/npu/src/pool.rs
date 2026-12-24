// SPDX-License-Identifier: MIT
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::{Condvar, Mutex, OnceLock};

struct Job {
    data: *const u8,
    call: unsafe fn(*const u8, usize),
}
unsafe impl Send for Job {}

struct Shared {
    pending: Mutex<usize>,
    cv: Condvar,
    panic: Mutex<Option<Box<dyn std::any::Any + Send + 'static>>>,
}

impl Shared {
    fn run_job(&self, job: Job, tid: usize) {
        let r = catch_unwind(AssertUnwindSafe(|| unsafe { (job.call)(job.data, tid) }));
        if let Err(p) = r {
            let mut slot = self.panic.lock().unwrap();
            if slot.is_none() { *slot = Some(p); }
        }
        let mut p = self.pending.lock().unwrap();
        *p -= 1;
        if *p == 0 { self.cv.notify_one(); }
    }
}

struct Pool {
    tx: Vec<SyncSender<Job>>,
    shared: std::sync::Arc<Shared>,
    dispatch: Mutex<()>,
}

unsafe fn tramp<F: Fn(usize) + Sync>(p: *const u8, tid: usize) {
    let f = &*(p as *const F);
    f(tid);
}

fn worker(rx: Receiver<Job>, shared: std::sync::Arc<Shared>) {
    let tid = TID.with(|t| t.get());
    while let Ok(job) = rx.recv() {
        shared.run_job(job, tid);
    }
}

thread_local! {
    static TID: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn pool() -> Option<&'static Pool> {
    static POOL: OnceLock<Option<Pool>> = OnceLock::new();
    POOL.get_or_init(|| {
        let n = std::thread::available_parallelism().map(|x| x.get()).unwrap_or(1).clamp(1, 8);
        if n <= 1 { return None; }
        let shared = std::sync::Arc::new(Shared {
            pending: Mutex::new(0),
            cv: Condvar::new(),
            panic: Mutex::new(None),
        });
        let mut tx = Vec::with_capacity(n);
        for i in 0..n {
            let (s, r) = sync_channel::<Job>(4);
            let sh = shared.clone();
            let _ = std::thread::Builder::new().name(format!("npu-pool-{i}")).spawn(move || {
                TID.with(|t| t.set(i));
                worker(r, sh);
            });
            tx.push(s);
        }
        Some(Pool { tx, shared, dispatch: Mutex::new(()) })
    }).as_ref()
}

pub fn threads() -> usize {
    pool().map(|p| p.tx.len()).unwrap_or(1)
}

pub fn run<F>(n: usize, func: &F)
where F: Fn(usize) + Sync {
    let p = match pool() { Some(p) => p, None => { func(0); return; } };
    let n = n.min(p.tx.len());
    if n <= 1 { func(0); return; }
    let _guard = p.dispatch.lock().unwrap();
    {
        let mut pend = p.shared.pending.lock().unwrap();
        *pend = n;
    }
    let job = Job { data: func as *const F as *const u8, call: tramp::<F> };
    for i in 0..n {
        // The job is Copy-like; clone raw representation via ManuallyDrop-free reconstruction.
        let j = Job { data: job.data, call: job.call };
        p.tx[i].send(j).expect("npu pool send");
    }
    let mut pend = p.shared.pending.lock().unwrap();
    while *pend > 0 { pend = p.shared.cv.wait(pend).unwrap(); }
    drop(pend);
    if let Some(panic) = p.shared.panic.lock().unwrap().take() {
        resume_unwind(panic);
    }
}
