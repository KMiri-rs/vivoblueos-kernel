// Thread::set_cleanup (thread/mod.rs:531) is safe and stores an Entry
// whose Closure variant is Box<dyn FnOnce()> with no Send bound
// (thread/mod.rs:88-91). At retirement the scheduler runs the closure inline
// after the stack switch onto the successor (scheduler/mod.rs:241, :297), i.e.
// on the hart that retired the child. A closure capturing an Rc then races
// with the installer's own Rc clone on the other hart.
extern crate alloc;
use alloc::{boxed::Box, rc::Rc, sync::Arc};
use blueos_test_macro::test;
use core::{
    cell::Cell,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
};

static GO: AtomicBool = AtomicBool::new(false);
static CHILD_CPU: AtomicUsize = AtomicUsize::new(usize::MAX);
static CLEANUP_CPU: AtomicUsize = AtomicUsize::new(usize::MAX);
static CLEANUP_STARTED: AtomicBool = AtomicBool::new(false);
static RACE: AtomicBool = AtomicBool::new(false);
static CLEANUPS: AtomicUsize = AtomicUsize::new(0);

// Wait for `slot` to leave `usize::MAX`, busy first so the child gets a chance
// to be picked up by the other hart, then yielding.
fn wait_cpu(slot: &AtomicUsize) -> usize {
    let mut n = 0usize;
    loop {
        let v = slot.load(Ordering::Acquire);
        if v != usize::MAX {
            return v;
        }
        n += 1;
        if n % 4096 == 0 {
            crate::scheduler::yield_me();
        }
        if n > 4_000_000 {
            return usize::MAX;
        }
    }
}

#[test]
fn poc1_set_cleanup_nosend_closure() {
    let parent_cpu = crate::arch::current_cpu_id();
    semihosting::println!("REPRO evidence parent_cpu={}", parent_cpu);
    let mut rounds_other = 0usize;
    let mut clones = 0usize;
    for round in 0..16 {
        GO.store(false, Ordering::Release);
        CHILD_CPU.store(usize::MAX, Ordering::Release);
        CLEANUP_CPU.store(usize::MAX, Ordering::Release);
        CLEANUP_STARTED.store(false, Ordering::Release);
        RACE.store(false, Ordering::Release);
        let rc = Rc::new(Cell::new(0i32));
        let rc2 = rc.clone();
        let child = crate::thread::Builder::new(crate::thread::Entry::Closure(Box::new(
            move || {
                CHILD_CPU.store(crate::arch::current_cpu_id(), Ordering::Release);
                while !GO.load(Ordering::Acquire) {
                    crate::scheduler::yield_me();
                }
            },
        )))
        .start();
        let child_cpu = wait_cpu(&CHILD_CPU);
        if child_cpu == usize::MAX || child_cpu == parent_cpu {
            // The race needs the retiring child on the other hart; this round
            // cannot satisfy it, so let the child retire without a cleanup.
            GO.store(true, Ordering::Release);
            drop(child);
            continue;
        }
        // set_cleanup is a safe method; the closure captures an Rc, which is
        // !Send, and that is exactly what the inline path allows.
        child.lock().set_cleanup(crate::thread::Entry::Closure(Box::new(move || {
            CLEANUP_CPU.store(crate::arch::current_cpu_id(), Ordering::Release);
            CLEANUPS.fetch_add(1, Ordering::Relaxed);
            CLEANUP_STARTED.store(true, Ordering::Release);
            // The cleanup runs with local IRQs off on the retiring child's
            // hart. Spin until the parent has recorded this hart and starts
            // the competing Rc::clone loop.
            while !RACE.load(Ordering::Acquire) {
                core::hint::spin_loop();
            }
            let _ = rc2.clone();
        })));
        semihosting::println!(
            "REPRO evidence round={} child_cpu={}",
            round,
            child_cpu
        );
        GO.store(true, Ordering::Release);
        while !CLEANUP_STARTED.load(Ordering::Acquire) {
            crate::scheduler::yield_me();
        }
        let cleanup_cpu = CLEANUP_CPU.load(Ordering::Acquire);
        semihosting::println!(
            "REPRO evidence round={} child_cpu={} cleanup_cpu={}",
            round,
            child_cpu,
            cleanup_cpu
        );
        semihosting::println!("REPRO trigger round={}", round);
        RACE.store(true, Ordering::Release);
        let mut n = 0usize;
        while n < 50_000 {
            let c = rc.clone();
            drop(c);
            n += 1;
            clones += 1;
            if n % 256 == 0 {
                crate::scheduler::yield_me();
            }
        }
        if child_cpu != parent_cpu && cleanup_cpu != parent_cpu {
            rounds_other += 1;
        }
        drop(child);
        drop(rc);
    }
    semihosting::println!(
        "REPRO evidence rounds_on_other_hart={} cleanups={} clones={}",
        rounds_other,
        CLEANUPS.load(Ordering::Relaxed),
        clones
    );
    semihosting::println!("REPRO after");
}

// Control: the same shape, but the closure captures an Arc<AtomicUsize> and
// both sides use fetch_add, so the shared update is atomic.
#[test]
fn control1_set_cleanup_atomic_closure() {
    let parent_cpu = crate::arch::current_cpu_id();
    semihosting::println!("REPRO evidence parent_cpu={}", parent_cpu);
    let counter = Arc::new(AtomicUsize::new(0));
    let mut rounds_other = 0usize;
    for round in 0..8 {
        GO.store(false, Ordering::Release);
        CHILD_CPU.store(usize::MAX, Ordering::Release);
        CLEANUP_CPU.store(usize::MAX, Ordering::Release);
        CLEANUP_STARTED.store(false, Ordering::Release);
        RACE.store(false, Ordering::Release);
        let c2 = counter.clone();
        let child = crate::thread::Builder::new(crate::thread::Entry::Closure(Box::new(
            move || {
                CHILD_CPU.store(crate::arch::current_cpu_id(), Ordering::Release);
                while !GO.load(Ordering::Acquire) {
                    crate::scheduler::yield_me();
                }
            },
        )))
        .start();
        let child_cpu = wait_cpu(&CHILD_CPU);
        if child_cpu == usize::MAX || child_cpu == parent_cpu {
            GO.store(true, Ordering::Release);
            drop(child);
            continue;
        }
        child.lock().set_cleanup(crate::thread::Entry::Closure(Box::new(move || {
            CLEANUP_CPU.store(crate::arch::current_cpu_id(), Ordering::Release);
            CLEANUPS.fetch_add(1, Ordering::Relaxed);
            CLEANUP_STARTED.store(true, Ordering::Release);
            while !RACE.load(Ordering::Acquire) {
                core::hint::spin_loop();
            }
            c2.fetch_add(1, Ordering::Relaxed);
        })));
        semihosting::println!(
            "REPRO evidence round={} child_cpu={}",
            round,
            child_cpu
        );
        GO.store(true, Ordering::Release);
        while !CLEANUP_STARTED.load(Ordering::Acquire) {
            crate::scheduler::yield_me();
        }
        let cleanup_cpu = CLEANUP_CPU.load(Ordering::Acquire);
        semihosting::println!(
            "REPRO evidence round={} child_cpu={} cleanup_cpu={}",
            round,
            child_cpu,
            cleanup_cpu
        );
        semihosting::println!("REPRO control trigger round={}", round);
        RACE.store(true, Ordering::Release);
        let mut n = 0usize;
        while n < 50_000 {
            counter.fetch_add(1, Ordering::Relaxed);
            n += 1;
            if n % 256 == 0 {
                crate::scheduler::yield_me();
            }
        }
        if child_cpu != parent_cpu && cleanup_cpu != parent_cpu {
            rounds_other += 1;
        }
        drop(child);
    }
    semihosting::println!(
        "REPRO control ok rounds_on_other_hart={} counter={}",
        rounds_other,
        counter.load(Ordering::Relaxed)
    );
}
