// `create_closure_waker` (socket_waker.rs:91-98) builds a `Waker` with
// `unsafe { Waker::from_raw(raw_waker) }` over a vtable whose clone, wake,
// wake_by_ref and drop use `Rc::from_raw` / `Rc::clone` / `Rc::drop`
// (socket_waker.rs:71-86). `Waker` is `Send + Sync`, so safe code may share
// the returned `Waker` with another thread; the std `RawWakerVTable` contract
// requires the vtable functions to be thread-safe.
extern crate alloc;
use alloc::boxed::Box;
use alloc::rc::Rc;
use blueos_test_macro::test;
use core::{
    cell::Cell,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
    task::Waker,
};

use crate::{
    scheduler,
    thread::{self, Entry},
};

static CHILD_CPU: AtomicUsize = AtomicUsize::new(usize::MAX);
static MAIN_CPU: AtomicUsize = AtomicUsize::new(usize::MAX);
static STOP: AtomicBool = AtomicBool::new(false);
static CLONES: AtomicUsize = AtomicUsize::new(0);

fn race_waker(waker: Waker) {
    let w2 = waker.clone();
    let _child = thread::Builder::new(Entry::Closure(Box::new(move || {
        CHILD_CPU.store(crate::arch::current_cpu_id(), Ordering::Release);
        semihosting::println!(
            "REPRO evidence child_cpu={}",
            crate::arch::current_cpu_id()
        );
        let mut n = 0usize;
        while !STOP.load(Ordering::Acquire) && n < 20000 {
            // clone -> Rc::from_raw + Rc::clone + forget (non-atomic refcount)
            let c = w2.clone();
            drop(c);
            n += 1;
        }
        CLONES.store(n, Ordering::Release);
    })))
    .start();
    MAIN_CPU.store(crate::arch::current_cpu_id(), Ordering::Release);
    semihosting::println!(
        "REPRO evidence main_cpu={} child_cpu={}",
        MAIN_CPU.load(Ordering::Acquire),
        CHILD_CPU.load(Ordering::Acquire)
    );
    semihosting::println!("REPRO trigger");
    // wake_by_ref -> Rc::from_raw + wake + forget; wake reads the Rc<Cell<bool>>
    let mut n = 0usize;
    while n < 20000 {
        waker.wake_by_ref();
        n += 1;
    }
    STOP.store(true, Ordering::Release);
    let mut spins = 0usize;
    while CLONES.load(Ordering::Acquire) == 0 && spins < 20000 {
        scheduler::yield_me();
        spins += 1;
    }
    semihosting::println!(
        "REPRO after wakes={} clones={}",
        n,
        CLONES.load(Ordering::Acquire)
    );
}

#[test]
fn poc1_rc_vtable_raced_from_two_threads() {
    let waker = crate::net::socket::socket_waker::create_closure_waker(
        alloc::string::String::from("kmiri-repro"),
        None,
        Rc::new(Cell::new(false)),
    );
    semihosting::println!("REPRO evidence waker_built=1 vtable=rc");
    race_waker(waker);
}

// Control: the same two-thread race on a Waker whose vtable is thread-safe
// (std's noop waker), so the racing pattern itself is not the defect.
#[test]
fn control1_thread_safe_waker_raced() {
    let waker = Waker::noop().clone();
    semihosting::println!("REPRO evidence waker_built=1 vtable=std");
    semihosting::println!("REPRO control ok");
    race_waker(waker);
}
