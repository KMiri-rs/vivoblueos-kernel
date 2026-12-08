// typed_atomic_ilist.rs:195 is `unsafe impl<T, A: Adapter<T>> Sync for
// AtomicListHead<T, A> {}` with no `T: Sync` bound, and owner() (lines 61-65)
// is a safe method that returns &T. Sharing &AtomicListHead<Foo, Ad> across
// harts therefore shares &Foo, so two harts can race on a Cell inside Foo.
extern crate alloc;
use alloc::{boxed::Box, sync::Arc};
use blueos_infra::{
    impl_simple_intrusive_adapter, intrusive::Adapter,
    list::typed_atomic_ilist::AtomicListHead,
};
use blueos_test_macro::test;
use core::{
    cell::Cell,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
};

struct Foo {
    cell: Cell<u32>,
    lh: AtomicListHead<Foo, FooAd>,
}

impl_simple_intrusive_adapter!(FooAd, Foo, lh);

fn leak_foo() -> &'static Foo {
    Box::leak(Box::new(Foo {
        cell: Cell::new(0),
        lh: AtomicListHead::new(),
    }))
}

// Run `f` on a second thread and `g` here, both `n` times. Both sides record
// their hart and `evidence` prints it before the race is released, so the SMP
// precondition is on the console even when the race stops the run.
fn race<F, G, E>(n: usize, f: F, g: G, evidence: E)
where
    F: Fn() + Send + 'static,
    G: Fn(),
    E: FnOnce(usize, usize),
{
    let ready = Arc::new(AtomicUsize::new(0));
    let go = Arc::new(AtomicBool::new(false));
    let done = Arc::new(AtomicBool::new(false));
    let cpu_f = Arc::new(AtomicUsize::new(usize::MAX));
    let r2 = ready.clone();
    let g2 = go.clone();
    let d2 = done.clone();
    let cf = cpu_f.clone();
    let cpu_g = crate::arch::current_cpu_id();
    crate::thread::spawn(move || {
        // Give the scheduler a chance to move this side off the other hart;
        // the claim is a two-hart race.
        let mut spins = 0usize;
        while crate::arch::current_cpu_id() == cpu_g && spins < 200_000 {
            crate::scheduler::yield_me();
            spins += 1;
        }
        cf.store(crate::arch::current_cpu_id(), Ordering::Relaxed);
        r2.fetch_add(1, Ordering::Release);
        while !g2.load(Ordering::Acquire) {
            crate::scheduler::yield_me();
        }
        for _ in 0..n {
            f();
        }
        d2.store(true, Ordering::Release);
    })
    .unwrap();
    while ready.load(Ordering::Acquire) != 1 {
        crate::scheduler::yield_me();
    }
    evidence(cpu_f.load(Ordering::Relaxed), cpu_g);
    go.store(true, Ordering::Release);
    for _ in 0..n {
        g();
    }
    while !done.load(Ordering::Acquire) {
        crate::scheduler::yield_me();
    }
}

#[test]
fn poc1_owner_cell_race_across_harts() {
    let foo = leak_foo();
    let h: &'static AtomicListHead<Foo, FooAd> = &foo.lh;
    semihosting::println!(
        "REPRO evidence offset={} head_addr={:#x} foo_addr={:#x}",
        FooAd::offset(),
        h as *const _ as usize,
        foo as *const _ as usize
    );
    let writes0 = Arc::new(AtomicUsize::new(0));
    let w0 = writes0.clone();
    let h1 = h;
    race(
        500,
        move || {
            let o = h1.owner();
            o.cell.set(o.cell.get().wrapping_add(1));
            w0.fetch_add(1, Ordering::Relaxed);
        },
        || {
            let o = h.owner();
            o.cell.set(o.cell.get().wrapping_add(1));
        },
        |hart0, hart1| {
            semihosting::println!("REPRO evidence hart0={} hart1={}", hart0, hart1);
            semihosting::println!("REPRO trigger");
        },
    );
    semihosting::println!(
        "REPRO evidence writes0={} count={}",
        writes0.load(Ordering::Relaxed),
        foo.cell.get()
    );
    semihosting::println!("REPRO after");
}

// Control: the same code shape, but each side owns its own Foo, so the two
// cells are different memory.
#[test]
fn control1_owner_on_distinct_foos() {
    let a = leak_foo();
    let b = leak_foo();
    let ha: &'static AtomicListHead<Foo, FooAd> = &a.lh;
    let hb: &'static AtomicListHead<Foo, FooAd> = &b.lh;
    semihosting::println!(
        "REPRO evidence distinct foo_addr={:#x} {:#x}",
        a as *const _ as usize,
        b as *const _ as usize
    );
    race(
        500,
        move || {
            let o = ha.owner();
            o.cell.set(o.cell.get().wrapping_add(1));
        },
        || {
            let o = hb.owner();
            o.cell.set(o.cell.get().wrapping_add(1));
        },
        |hart0, hart1| {
            semihosting::println!("REPRO evidence hart0={} hart1={}", hart0, hart1);
            semihosting::println!("REPRO control trigger");
        },
    );
    semihosting::println!(
        "REPRO control ok a={} b={}",
        a.cell.get(),
        b.cell.get()
    );
}
