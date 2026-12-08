// recursive Mutex::lock_guard hands out two live &mut T to the same
// UnsafeCell. The claim also says the guard is Send; it is not: MutexGuard
// holds &UnsafeCell<T>, and UnsafeCell<T> is !Sync, so the guard is !Send.
// The aliasing half is only checkable under tb/sb, which cannot boot here.
extern crate alloc;
use alloc::boxed::Box;
use blueos_infra::tinyarc::TinyArc;
use blueos_test_macro::test;
use core::cell::UnsafeCell;

use crate::sync::mutex::Mutex;

#[test]
fn poc1_recursive_guards_aliasing() {
    let m: &'static TinyArc<Mutex> = Box::leak(Box::new(Mutex::create()));
    let cell: &'static UnsafeCell<u32> = Box::leak(Box::new(UnsafeCell::new(0u32)));
    let mut g1 = m.lock_guard(cell);
    let mut g2 = m.lock_guard(cell);
    semihosting::println!("REPRO evidence guards=2");
    semihosting::println!("REPRO trigger");
    core::mem::swap(&mut *g1, &mut *g2);
    semihosting::println!("REPRO after g1={} g2={}", *g1, *g2);
}

// Control: one guard only.
#[test]
fn control1_single_guard() {
    let m: &'static TinyArc<Mutex> = Box::leak(Box::new(Mutex::create()));
    let cell: &'static UnsafeCell<u32> = Box::leak(Box::new(UnsafeCell::new(0u32)));
    let mut g = m.lock_guard(cell);
    semihosting::println!("REPRO evidence guards=1");
    semihosting::println!("REPRO control ok");
    *g = 2;
    semihosting::println!("REPRO after g={}", *g);
}
