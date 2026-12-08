// the once-signal handler is `Box<dyn FnOnce()>` with no Send bound
// (thread/mod.rs:744-747), so a handler that captures an Rc runs on the
// target thread while the caller keeps using its own Rc clone.
extern crate alloc;
use alloc::{boxed::Box, rc::Rc};
use blueos_test_macro::test;
use core::{
    cell::Cell,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
};

use crate::{
    arch,
    scheduler::{self, InsertToEnd},
    sync::semaphore::Semaphore,
    thread::{self, Entry},
};

static TARGET_CPU: AtomicUsize = AtomicUsize::new(usize::MAX);
static HANDLER_CPU: AtomicUsize = AtomicUsize::new(usize::MAX);
static HANDLER_RUNS: AtomicUsize = AtomicUsize::new(0);
static MAIN_CPU: AtomicUsize = AtomicUsize::new(usize::MAX);
static STOP: AtomicBool = AtomicBool::new(false);

// The target blocks on a semaphore, the caller registers a handler that
// captures an Rc, then releases the semaphore. The resumed target runs the
// handler (finish_resumption -> handle_signals) while the caller spins on its
// own Rc clone.
#[test]
fn poc1_once_handler_moves_rc_across_harts() {
    let sema = Semaphore::create();
    sema.init(0);
    let rc = Rc::new(Cell::new(0usize));
    let rc_main = rc.clone();
    let rc_handler = rc.clone();
    let s2 = sema.clone();
    let target = thread::Builder::new(Entry::Closure(Box::new(move || {
        TARGET_CPU.store(arch::current_cpu_id(), Ordering::Release);
        let _ok = s2.acquire_notimeout::<InsertToEnd>();
        while !STOP.load(Ordering::Acquire) {
            scheduler::yield_me();
        }
    })))
    .set_priority(5)
    .build();
    scheduler::queue_ready_thread(thread::IDLE, target.clone()).unwrap();
    let mut spins = 0usize;
    while sema.wait_queue().is_empty() {
        scheduler::yield_me();
        spins += 1;
        if spins > 20000 {
            break;
        }
    }
    semihosting::println!(
        "REPRO evidence target_queued=1 spins={} target_cpu={}",
        spins,
        TARGET_CPU.load(Ordering::Acquire)
    );
    target.lock().kill_with_once_handler(10, move || {
        HANDLER_CPU.store(arch::current_cpu_id(), Ordering::Release);
        HANDLER_RUNS.fetch_add(1, Ordering::Relaxed);
        for _ in 0..20000 {
            rc_handler.set(rc_handler.get() + 1);
        }
    });
    semihosting::println!("REPRO evidence handler_registered=1");
    MAIN_CPU.store(arch::current_cpu_id(), Ordering::Release);
    semihosting::println!(
        "REPRO evidence main_cpu={}",
        MAIN_CPU.load(Ordering::Acquire)
    );
    semihosting::println!("REPRO trigger");
    sema.release();
    for _ in 0..40000 {
        rc_main.set(rc_main.get() + 1);
    }
    STOP.store(true, Ordering::Release);
    for _ in 0..100 {
        scheduler::yield_me();
    }
    semihosting::println!(
        "REPRO evidence handler_cpu={} handler_runs={}",
        HANDLER_CPU.load(Ordering::Acquire),
        HANDLER_RUNS.load(Ordering::Acquire)
    );
    semihosting::println!("REPRO after rc={}", rc_main.get());
}

// Control: the same handler with a Send bound in practice (an Arc instead of
// an Rc), so no !Send value crosses to the target thread.
#[test]
fn control1_once_handler_arc_across_harts() {
    let sema = Semaphore::create();
    sema.init(0);
    let counter = alloc::sync::Arc::new(AtomicUsize::new(0));
    let c_main = counter.clone();
    let c_handler = counter.clone();
    let s2 = sema.clone();
    let target = thread::Builder::new(Entry::Closure(Box::new(move || {
        TARGET_CPU.store(arch::current_cpu_id(), Ordering::Release);
        let _ok = s2.acquire_notimeout::<InsertToEnd>();
        while !STOP.load(Ordering::Acquire) {
            scheduler::yield_me();
        }
    })))
    .set_priority(5)
    .build();
    scheduler::queue_ready_thread(thread::IDLE, target.clone()).unwrap();
    let mut spins = 0usize;
    while sema.wait_queue().is_empty() {
        scheduler::yield_me();
        spins += 1;
        if spins > 20000 {
            break;
        }
    }
    target.lock().kill_with_once_handler(10, move || {
        HANDLER_CPU.store(arch::current_cpu_id(), Ordering::Release);
        HANDLER_RUNS.fetch_add(1, Ordering::Relaxed);
        for _ in 0..20000 {
            c_handler.fetch_add(1, Ordering::Relaxed);
        }
    });
    semihosting::println!("REPRO evidence handler_registered=1");
    semihosting::println!("REPRO control ok");
    sema.release();
    for _ in 0..40000 {
        c_main.fetch_add(1, Ordering::Relaxed);
    }
    STOP.store(true, Ordering::Release);
    for _ in 0..100 {
        scheduler::yield_me();
    }
    semihosting::println!(
        "REPRO evidence handler_cpu={} handler_runs={}",
        HANDLER_CPU.load(Ordering::Acquire),
        HANDLER_RUNS.load(Ordering::Acquire)
    );
    semihosting::println!("REPRO after count={}", c_main.load(Ordering::Relaxed));
}
