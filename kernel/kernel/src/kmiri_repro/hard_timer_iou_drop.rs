// dropping the Iou returned by add_hard_timer does not unlink the Timer;
// after the Timer is freed the timer interrupt still walks HW_TIMERS.
extern crate alloc;
use alloc::boxed::Box;
use blueos_test_macro::test;

use crate::{
    scheduler,
    time::{
        Tick,
        timer::{Timer, TimerMode, add_hard_timer, remove_hard_timer},
    },
};

#[test]
fn poc1_iou_drop_leaves_timer_linked() {
    let deadline = Tick::after(Tick(10));
    let mut tm = Box::new(Timer::new());
    tm.mode = TimerMode::Deadline(deadline);
    semihosting::println!("REPRO evidence timer_addr={:#x}", &*tm as *const _ as usize);
    let iou = add_hard_timer(&mut *tm).unwrap();
    semihosting::println!("REPRO evidence iou_alive=1");
    drop(iou);
    semihosting::println!("REPRO evidence iou_dropped=1");
    drop(tm);
    semihosting::println!("REPRO evidence timer_freed=1");
    semihosting::println!("REPRO trigger");
    scheduler::suspend_me_until::<()>(deadline.add(Tick(5)), None);
    semihosting::println!("REPRO after");
}

// Control: unlink the timer with remove_hard_timer before freeing it.
#[test]
fn control1_remove_timer_before_drop() {
    let deadline = Tick::after(Tick(10));
    let mut tm = Box::new(Timer::new());
    tm.mode = TimerMode::Deadline(deadline);
    let iou = add_hard_timer(&mut *tm).unwrap();
    let iou = remove_hard_timer(iou).unwrap();
    semihosting::println!("REPRO evidence timer_unlinked=1");
    drop(iou);
    drop(tm);
    semihosting::println!("REPRO control ok");
    scheduler::suspend_me_until::<()>(deadline.add(Tick(5)), None);
    semihosting::println!("REPRO after");
}
