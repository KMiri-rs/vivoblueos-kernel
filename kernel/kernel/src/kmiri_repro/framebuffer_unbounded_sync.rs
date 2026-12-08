// `unsafe impl<T: FramebufferOps> Send/Sync for FramebufferDevice<T>`
// (devices/framebuffer.rs:204-205) has no `T: Send + Sync` bound. `RwLock`
// (infra/src/tinyrwlock.rs) allows any number of readers at once, and
// `FramebufferDevice::fixed_info` calls `T::fixed_info(&self)` under that
// *read* lock (framebuffer.rs:249-251), so two threads can run a `!Sync`
// implementation's `&self` method at the same time.
//
// Tier 2: `FramebufferOps` has no `Send`/`Sync` supertrait and
// `FramebufferDevice::new` is a safe function, so wrapping a `Cell`-carrying
// ops type and sharing it with another thread is ordinary safe code. The
// `thread::spawn` call below is accepted only because of the unconditional
// `unsafe impl Send/Sync`.

extern crate alloc;

use blueos_infra::tinyrwlock::RwLock;
use blueos_test_macro::test;
use core::{
    cell::Cell,
    sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering},
};
use embedded_io::ErrorKind;

use crate::devices::framebuffer::{
    FramebufferDevice, FramebufferFixedInfo, FramebufferOps, FramebufferVariableInfo,
};

const ITERS: usize = 4000;
static HITS: AtomicUsize = AtomicUsize::new(0);
static CPU_A: AtomicUsize = AtomicUsize::new(usize::MAX);
static CPU_B: AtomicUsize = AtomicUsize::new(usize::MAX);
static DONE: AtomicBool = AtomicBool::new(false);

// A `!Sync` framebuffer implementation: every `&self` method may touch the Cell.
struct CellOps {
    hits: Cell<u32>,
}

impl FramebufferOps for CellOps {
    fn fixed_info(&self) -> Result<FramebufferFixedInfo, ErrorKind> {
        self.hits.set(self.hits.get().wrapping_add(1));
        Ok(FramebufferFixedInfo::default())
    }

    fn variable_info(&self) -> Result<FramebufferVariableInfo, ErrorKind> {
        Ok(FramebufferVariableInfo::default())
    }

    fn set_variable_info(
        &mut self,
        variable_info: &FramebufferVariableInfo,
    ) -> Result<FramebufferVariableInfo, ErrorKind> {
        Ok(*variable_info)
    }

    fn read_bytes(&mut self, _offset: u64, buf: &mut [u8]) -> Result<usize, ErrorKind> {
        Ok(buf.len())
    }

    fn write_bytes(&mut self, _offset: u64, buf: &[u8]) -> Result<usize, ErrorKind> {
        Ok(buf.len())
    }

    fn byte_len(&self) -> Result<u64, ErrorKind> {
        Ok(4096)
    }
}

// Same shape, but the counter is atomic, so concurrent readers do not race.
struct AtomicOps {
    hits: AtomicU32,
}

impl FramebufferOps for AtomicOps {
    fn fixed_info(&self) -> Result<FramebufferFixedInfo, ErrorKind> {
        self.hits.fetch_add(1, Ordering::Relaxed);
        Ok(FramebufferFixedInfo::default())
    }

    fn variable_info(&self) -> Result<FramebufferVariableInfo, ErrorKind> {
        Ok(FramebufferVariableInfo::default())
    }

    fn set_variable_info(
        &mut self,
        variable_info: &FramebufferVariableInfo,
    ) -> Result<FramebufferVariableInfo, ErrorKind> {
        Ok(*variable_info)
    }

    fn read_bytes(&mut self, _offset: u64, buf: &mut [u8]) -> Result<usize, ErrorKind> {
        Ok(buf.len())
    }

    fn write_bytes(&mut self, _offset: u64, buf: &[u8]) -> Result<usize, ErrorKind> {
        Ok(buf.len())
    }

    fn byte_len(&self) -> Result<u64, ErrorKind> {
        Ok(4096)
    }
}

fn cell_device() -> &'static FramebufferDevice<CellOps> {
    let ops = alloc::sync::Arc::new(RwLock::new(CellOps { hits: Cell::new(0) }));
    alloc::boxed::Box::leak(alloc::boxed::Box::new(FramebufferDevice::new(0, ops)))
}

fn atomic_device() -> &'static FramebufferDevice<AtomicOps> {
    let ops = alloc::sync::Arc::new(RwLock::new(AtomicOps {
        hits: AtomicU32::new(0),
    }));
    alloc::boxed::Box::leak(alloc::boxed::Box::new(FramebufferDevice::new(0, ops)))
}

fn race(dev: &'static FramebufferDevice<CellOps>) {
    HITS.store(0, Ordering::Relaxed);
    DONE.store(false, Ordering::Relaxed);
    let d = dev;
    // `thread::spawn` requires `F: Send`; the move is accepted only because of
    // the unconditional `unsafe impl Send/Sync for FramebufferDevice<T>`.
    let child = crate::thread::spawn(move || {
        CPU_A.store(crate::arch::current_cpu_id(), Ordering::Release);
        for _ in 0..ITERS {
            let _ = d.fixed_info();
            HITS.fetch_add(1, Ordering::Relaxed);
        }
        DONE.store(true, Ordering::Release);
    })
    .expect("thread::spawn refused the framebuffer device");

    CPU_B.store(crate::arch::current_cpu_id(), Ordering::Release);
    for _ in 0..ITERS {
        let _ = dev.fixed_info();
        HITS.fetch_add(1, Ordering::Relaxed);
    }
    while !DONE.load(Ordering::Acquire) {
        crate::scheduler::yield_me();
    }
    // Keep the child's ThreadNode alive so nothing but the race happens here.
    drop(child);
}

fn race_atomic(dev: &'static FramebufferDevice<AtomicOps>) {
    HITS.store(0, Ordering::Relaxed);
    DONE.store(false, Ordering::Relaxed);
    let d = dev;
    let child = crate::thread::spawn(move || {
        CPU_A.store(crate::arch::current_cpu_id(), Ordering::Release);
        for _ in 0..ITERS {
            let _ = d.fixed_info();
            HITS.fetch_add(1, Ordering::Relaxed);
        }
        DONE.store(true, Ordering::Release);
    })
    .expect("thread::spawn refused the framebuffer device");

    CPU_B.store(crate::arch::current_cpu_id(), Ordering::Release);
    for _ in 0..ITERS {
        let _ = dev.fixed_info();
        HITS.fetch_add(1, Ordering::Relaxed);
    }
    while !DONE.load(Ordering::Acquire) {
        crate::scheduler::yield_me();
    }
    drop(child);
}

#[test]
fn poc1_framebuffer_cell_ops_across_harts() {
    let dev = cell_device();
    semihosting::println!("REPRO trigger");
    race(dev);
    semihosting::println!(
        "REPRO evidence iters={} cpu_a={} cpu_b={}",
        HITS.load(Ordering::Relaxed),
        CPU_A.load(Ordering::Acquire),
        CPU_B.load(Ordering::Acquire)
    );
    semihosting::println!("REPRO after");
}

#[test]
fn control1_framebuffer_atomic_ops_across_harts() {
    let dev = atomic_device();
    semihosting::println!("REPRO control ok");
    race_atomic(dev);
    semihosting::println!(
        "REPRO evidence iters={} cpu_a={} cpu_b={}",
        HITS.load(Ordering::Relaxed),
        CPU_A.load(Ordering::Acquire),
        CPU_B.load(Ordering::Acquire)
    );
    semihosting::println!("REPRO after");
}
