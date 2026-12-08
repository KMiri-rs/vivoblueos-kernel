// `TimerCallback::Do(Box<dyn Fn()>)` has no `Send` bound (timer.rs:125)
// and `Timer::callback` is a public field (timer.rs:168). `add_soft_timer` is
// a safe `pub fn` (timer.rs:321). The soft-timer worker thread runs the
// callback (`run_soft_timer` -> `post_expire` -> `execute_callback` -> `f()`,
// timer_manager.rs:36), so a closure that captures an `Rc<Cell<u32>>` is
// invoked on another hart while the creator keeps using its own clone.
extern crate alloc;
use alloc::{boxed::Box, rc::Rc};
use blueos_test_macro::test;
use core::{
    cell::Cell,
    sync::atomic::{AtomicUsize, Ordering},
};

use crate::{
    arch,
    scheduler,
    time::timer::{Timer, TimerCallback, add_soft_timer, remove_soft_timer},
};

static CB_CPU: AtomicUsize = AtomicUsize::new(usize::MAX);
static CB_HITS: AtomicUsize = AtomicUsize::new(0);
static MAIN_CPU: AtomicUsize = AtomicUsize::new(usize::MAX);

#[test]
fn poc1_soft_timer_rc_callback_across_harts() {
    let cell = Rc::new(Cell::new(0u32));
    let mine = cell.clone();
    let mut timer = Timer::new();
    timer.callback = TimerCallback::Do(Box::new(move || {
        CB_CPU.store(arch::current_cpu_id(), Ordering::Release);
        semihosting::println!(
            "REPRO evidence cb_cpu={}",
            arch::current_cpu_id()
        );
        CB_HITS.fetch_add(1, Ordering::Relaxed);
        cell.set(cell.get().wrapping_add(1));
    }));
    let iou = add_soft_timer(&mut timer).unwrap();
    MAIN_CPU.store(arch::current_cpu_id(), Ordering::Release);
    semihosting::println!(
        "REPRO evidence timer_linked=1 main_cpu={}",
        MAIN_CPU.load(Ordering::Acquire)
    );
    semihosting::println!("REPRO trigger");
    // The worker's `cell.set` races these non-atomic writes.
    for _ in 0..20000 {
        mine.set(mine.get().wrapping_add(1));
    }
    let mut spins = 0usize;
    while CB_HITS.load(Ordering::Acquire) == 0 && spins < 20000 {
        scheduler::yield_me();
        spins += 1;
    }
    semihosting::println!(
        "REPRO after cb_hits={} cb_cpu={} main_cpu={}",
        CB_HITS.load(Ordering::Acquire),
        CB_CPU.load(Ordering::Acquire),
        MAIN_CPU.load(Ordering::Acquire)
    );
    let iou = remove_soft_timer(iou).unwrap();
    drop(timer);
    drop(iou);
}

// Control: the same timer with a callback that captures an Arc<AtomicUsize>
// and an atomic spin loop, so no non-atomic state crosses to the worker.
#[test]
fn control1_soft_timer_arc_atomic_callback() {
    let counter = alloc::sync::Arc::new(AtomicUsize::new(0));
    let c_cb = counter.clone();
    let mut timer = Timer::new();
    timer.callback = TimerCallback::Do(Box::new(move || {
        CB_CPU.store(arch::current_cpu_id(), Ordering::Release);
        semihosting::println!(
            "REPRO evidence cb_cpu={}",
            arch::current_cpu_id()
        );
        CB_HITS.fetch_add(1, Ordering::Relaxed);
        c_cb.fetch_add(1, Ordering::Relaxed);
    }));
    let iou = add_soft_timer(&mut timer).unwrap();
    MAIN_CPU.store(arch::current_cpu_id(), Ordering::Release);
    semihosting::println!("REPRO control ok");
    for _ in 0..20000 {
        counter.fetch_add(1, Ordering::Relaxed);
    }
    let mut spins = 0usize;
    while CB_HITS.load(Ordering::Acquire) == 0 && spins < 20000 {
        scheduler::yield_me();
        spins += 1;
    }
    semihosting::println!(
        "REPRO after cb_hits={} cb_cpu={} main_cpu={}",
        CB_HITS.load(Ordering::Acquire),
        CB_CPU.load(Ordering::Acquire),
        MAIN_CPU.load(Ordering::Acquire)
    );
    let iou = remove_soft_timer(iou).unwrap();
    drop(timer);
    drop(iou);
}
