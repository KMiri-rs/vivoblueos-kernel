// `unsafe impl Sync for Thread` (thread/mod.rs:1136) claims shared
// `&Thread` uses do not race. The lock comment (thread/mod.rs:311-314) says the
// lock protects every non-atomic field, but `get_alien_ptr` (thread/mod.rs:980)
// reads the plain `Option<NonNull<c_void>>` field at :325 without taking it,
// while `set_alien_ptr` (thread/mod.rs:969) writes it under the lock on the
// other hart.
extern crate alloc;
use alloc::boxed::Box;
use blueos_test_macro::test;
use core::{
    ffi::c_void,
    ptr::NonNull,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
};

use crate::{
    arch,
    scheduler,
    thread::{self, Entry, Thread},
};

static CHILD_CPU: AtomicUsize = AtomicUsize::new(usize::MAX);
static MAIN_CPU: AtomicUsize = AtomicUsize::new(usize::MAX);
static DONE: AtomicBool = AtomicBool::new(false);

// Keep the read in a non-inlined function so every loop iteration really
// loads the field (a plain read of a field the compiler cannot see being
// written could otherwise be hoisted out of the loop).
#[inline(never)]
fn read_alien(t: &Thread) -> Option<NonNull<c_void>> {
    t.get_alien_ptr()
}

// The child writes alien_ptr under the thread lock on its hart while the
// parent reads it without the lock on the other hart.
#[test]
fn poc1_alien_ptr_race_across_harts() {
    let child = thread::Builder::new(Entry::Closure(Box::new(|| {
        CHILD_CPU.store(arch::current_cpu_id(), Ordering::Release);
        semihosting::println!(
            "REPRO evidence child_cpu={}",
            arch::current_cpu_id()
        );
        let t = scheduler::current_thread();
        let p = NonNull::new(0x1000usize as *mut c_void).unwrap();
        for _ in 0..4000 {
            t.lock().set_alien_ptr(p);
        }
        DONE.store(true, Ordering::Release);
    })))
    .start();
    MAIN_CPU.store(arch::current_cpu_id(), Ordering::Release);
    semihosting::println!(
        "REPRO evidence main_cpu={} child_cpu={}",
        MAIN_CPU.load(Ordering::Acquire),
        CHILD_CPU.load(Ordering::Acquire)
    );
    semihosting::println!("REPRO trigger");
    let mut reads = 0usize;
    while !DONE.load(Ordering::Acquire) && reads < 200_000 {
        let _ = read_alien(&child);
        reads += 1;
    }
    semihosting::println!(
        "REPRO after reads={} child_cpu={}",
        reads,
        CHILD_CPU.load(Ordering::Acquire)
    );
}

// Control: the same loop, but the reader takes the thread lock, so the two
// accesses are ordered and the race is gone.
#[test]
fn control1_alien_ptr_under_lock() {
    let child = thread::Builder::new(Entry::Closure(Box::new(|| {
        CHILD_CPU.store(arch::current_cpu_id(), Ordering::Release);
        semihosting::println!(
            "REPRO evidence child_cpu={}",
            arch::current_cpu_id()
        );
        let t = scheduler::current_thread();
        let p = NonNull::new(0x1000usize as *mut c_void).unwrap();
        for _ in 0..4000 {
            t.lock().set_alien_ptr(p);
        }
        DONE.store(true, Ordering::Release);
    })))
    .start();
    MAIN_CPU.store(arch::current_cpu_id(), Ordering::Release);
    semihosting::println!(
        "REPRO evidence main_cpu={} child_cpu={}",
        MAIN_CPU.load(Ordering::Acquire),
        CHILD_CPU.load(Ordering::Acquire)
    );
    semihosting::println!("REPRO control ok");
    let mut reads = 0usize;
    while !DONE.load(Ordering::Acquire) && reads < 200_000 {
        let _g = child.lock();
        let _ = read_alien(&child);
        reads += 1;
    }
    semihosting::println!("REPRO after reads={}", reads);
}
