// `TimerCallback::UnsafePosix(unsafe extern "C" fn(*mut c_void),
// *mut c_void)` is a public variant (timer.rs:130-133), `Timer::callback` is a
// public field and `add_hard_timer` is a safe `pub fn` (timer.rs:344). None of
// them documents that the function must be safe to call with the supplied
// argument. `execute_callback` then does `unsafe { f(*arg) }`
// (timer_manager.rs:38) with whatever pointer safe code stored.
use blueos_test_macro::test;
use core::ffi::c_void;

use crate::{
    scheduler,
    time::timer::{Timer, TimerCallback, add_hard_timer, remove_hard_timer},
};

// Witness: the contract of this function is that `arg` is a valid, aligned
// pointer to a u8. Its body is sound for every argument that meets that
// contract; the obligation to pass one belongs to the caller. The caller here
// is the kernel's `unsafe { f(*arg) }` at timer_manager.rs:38.
unsafe extern "C" fn write_byte(arg: *mut c_void) {
    // SAFETY: the caller must pass a valid, aligned pointer to a u8, as
   // documented on this function. The kernel passes the stored argument.
    unsafe { *(arg as *mut u8) = 1 };
}

static mut BYTE: u8 = 0;

#[test]
fn poc1_unsafe_posix_with_null_arg() {
    let mut timer = Timer::new();
    timer.callback = TimerCallback::UnsafePosix(write_byte, core::ptr::null_mut());
    let iou = add_hard_timer(&mut timer).unwrap();
    semihosting::println!("REPRO evidence timer_linked=1 arg=0");
    semihosting::println!("REPRO trigger");
    let mut spins = 0usize;
    while spins < 2000 {
        scheduler::yield_me();
        spins += 1;
    }
    semihosting::println!("REPRO after spins={}", spins);
    let iou = remove_hard_timer(iou).unwrap();
    drop(timer);
    drop(iou);
}

// Control: the same callback with the argument its contract asks for (a valid
// pointer to a u8), so the kernel's call meets the witness's precondition.
#[test]
fn control1_unsafe_posix_with_valid_arg() {
    let mut timer = Timer::new();
    // SAFETY: BYTE is a static u8; no other code writes it in this test.
    let arg = unsafe { core::ptr::addr_of_mut!(BYTE) as *mut c_void };
    timer.callback = TimerCallback::UnsafePosix(write_byte, arg);
    let iou = add_hard_timer(&mut timer).unwrap();
    semihosting::println!("REPRO evidence timer_linked=1 arg=static");
    semihosting::println!("REPRO control ok");
    let mut spins = 0usize;
    while spins < 2000 {
        scheduler::yield_me();
        spins += 1;
    }
    semihosting::println!("REPRO after spins={}", spins);
    let iou = remove_hard_timer(iou).unwrap();
    drop(timer);
    drop(iou);
}
