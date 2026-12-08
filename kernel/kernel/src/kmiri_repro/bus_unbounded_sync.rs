// `unsafe impl<B: BusInterface> Send for Bus<B>` and `... Sync`
// (devices/bus/mod.rs:33-34) have no `B: Send + Sync` bound, and
// `BusInterface` is an empty safe trait. A `Bus` over an interface that owns
// an `Rc` is therefore `Send`, so `thread::spawn` (which requires `F: Send`)
// moves it to another hart, where the two harts clone the same non-atomic
// `Rc` refcount.
//
// Tier 2: `Bus::new` is a safe associated function and `BusInterface` has no
// supertraits, so `Bus<RcInterface>` is a well-typed safe value. The `spawn`
// below compiles only because of the unconditional `unsafe impl Send`.

extern crate alloc;

use blueos_test_macro::test;
use core::{
    cell::Cell,
    sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering},
};

use crate::devices::bus::{Bus, BusInterface};
use alloc::rc::Rc;

const ITERS: usize = 4000;
static READY: AtomicUsize = AtomicUsize::new(0);
static DONE: AtomicBool = AtomicBool::new(false);
static ITERS_DONE: AtomicUsize = AtomicUsize::new(0);
static CPU_A: AtomicUsize = AtomicUsize::new(usize::MAX);
static CPU_B: AtomicUsize = AtomicUsize::new(usize::MAX);

// A `!Send` interface: the `Rc` refcount is a non-atomic `Cell`.
struct RcInterface(Rc<Cell<u32>>);

impl BusInterface for RcInterface {}

// Control: the same shape with a `Send + Sync` refcount.
struct ArcInterface(alloc::sync::Arc<AtomicU32>);

impl BusInterface for ArcInterface {}

fn wait_both() {
    READY.fetch_add(1, Ordering::SeqCst);
    while READY.load(Ordering::SeqCst) < 2 {
        crate::scheduler::yield_me();
    }
}

#[test]
fn poc1_bus_moves_an_rc_to_another_hart() {
    READY.store(0, Ordering::SeqCst);
    DONE.store(false, Ordering::Relaxed);
    ITERS_DONE.store(0, Ordering::Relaxed);

    let rc = Rc::new(Cell::new(0u32));
    let bus = Bus::new(RcInterface(rc.clone()));
    semihosting::println!("REPRO trigger");
    let child = crate::thread::spawn(move || {
        CPU_A.store(crate::arch::current_cpu_id(), Ordering::Release);
        wait_both();
        for _ in 0..ITERS {
            let intf = bus.intf.0.lock();
            let _ = Rc::clone(&intf.0);
            ITERS_DONE.fetch_add(1, Ordering::Relaxed);
        }
        DONE.store(true, Ordering::Release);
    });
    assert!(child.is_some(), "thread::spawn refused Bus<RcInterface>");

    CPU_B.store(crate::arch::current_cpu_id(), Ordering::Release);
    wait_both();
    for _ in 0..ITERS {
        let _ = Rc::clone(&rc);
        ITERS_DONE.fetch_add(1, Ordering::Relaxed);
    }
    while !DONE.load(Ordering::Acquire) {
        crate::scheduler::yield_me();
    }
    semihosting::println!(
        "REPRO evidence iters={} cpu_a={} cpu_b={}",
        ITERS_DONE.load(Ordering::Relaxed),
        CPU_A.load(Ordering::Acquire),
        CPU_B.load(Ordering::Acquire)
    );
    semihosting::println!("REPRO after");
    drop(child);
}

#[test]
fn control1_bus_with_a_send_interface() {
    READY.store(0, Ordering::SeqCst);
    DONE.store(false, Ordering::Relaxed);
    ITERS_DONE.store(0, Ordering::Relaxed);

    let arc = alloc::sync::Arc::new(AtomicU32::new(0));
    let bus = Bus::new(ArcInterface(arc.clone()));
    semihosting::println!("REPRO control ok");
    let child = crate::thread::spawn(move || {
        CPU_A.store(crate::arch::current_cpu_id(), Ordering::Release);
        wait_both();
        for _ in 0..ITERS {
            let intf = bus.intf.0.lock();
            let _ = alloc::sync::Arc::clone(&intf.0);
            ITERS_DONE.fetch_add(1, Ordering::Relaxed);
        }
        DONE.store(true, Ordering::Release);
    });
    assert!(child.is_some());

    CPU_B.store(crate::arch::current_cpu_id(), Ordering::Release);
    wait_both();
    for _ in 0..ITERS {
        let _ = alloc::sync::Arc::clone(&arc);
        ITERS_DONE.fetch_add(1, Ordering::Relaxed);
    }
    while !DONE.load(Ordering::Acquire) {
        crate::scheduler::yield_me();
    }
    semihosting::println!(
        "REPRO evidence iters={} cpu_a={} cpu_b={}",
        ITERS_DONE.load(Ordering::Relaxed),
        CPU_A.load(Ordering::Acquire),
        CPU_B.load(Ordering::Acquire)
    );
    semihosting::println!("REPRO after");
    drop(child);
}
