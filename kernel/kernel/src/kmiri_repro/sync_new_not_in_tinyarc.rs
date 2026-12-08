// blocking on a Semaphore / EventFlags / MessageQueue that is not
// inside a TinyArc makes arc_self() forge a TinyArc and bump a refcount past
// the object (semaphore.rs:72, event_flags.rs:87, mqueue.rs:142).
extern crate alloc;
use alloc::boxed::Box;
use blueos_test_macro::test;
use core::ptr;

use crate::{
    scheduler::InsertToEnd,
    sync::{
        event_flags::{EventFlags, EventFlagsMode},
        mqueue::MessageQueue,
        semaphore::Semaphore,
    },
    time::Tick,
};

#[test]
fn poc1_semaphore_new_arc_self() {
    let sema = Box::new(Semaphore::new());
    sema.init(0);
    semihosting::println!("REPRO evidence sema_addr={:#x}", &*sema as *const _ as usize);
    semihosting::println!(
        "REPRO evidence sema_size={}",
        core::mem::size_of::<Semaphore>()
    );
    semihosting::println!("REPRO trigger");
    let ok = sema.acquire_timeout::<InsertToEnd>(Tick(1));
    semihosting::println!("REPRO after ok={}", ok);
}

#[test]
fn poc2_eventflags_new_arc_self() {
    let ev = Box::new(EventFlags::new());
    ev.init(0);
    semihosting::println!("REPRO evidence ev_addr={:#x}", &*ev as *const _ as usize);
    semihosting::println!(
        "REPRO evidence ev_size={}",
        core::mem::size_of::<EventFlags>()
    );
    semihosting::println!("REPRO trigger");
    let r = ev.wait::<InsertToEnd>(1, EventFlagsMode::ANY, Tick(1));
    semihosting::println!("REPRO after ok={}", r.is_ok());
}

#[test]
fn poc3_mqueue_new_arc_self() {
    let q = Box::new(MessageQueue::new(8, 1, ptr::null_mut()).unwrap());
    q.init();
    semihosting::println!("REPRO evidence mq_addr={:#x}", &*q as *const _ as usize);
    semihosting::println!(
        "REPRO evidence mq_size={}",
        core::mem::size_of::<MessageQueue>()
    );
    semihosting::println!("REPRO trigger");
    let mut buf = [0u8; 8];
    let r = q.recv(&mut buf, 8, Tick(1));
    semihosting::println!("REPRO after ok={}", r.is_ok());
}

// Control: the same semaphore built by create(), i.e. inside a TinyArc.
#[test]
fn control1_semaphore_create_arc_self() {
    let sema = Semaphore::create();
    sema.init(0);
    semihosting::println!("REPRO evidence sema_addr={:#x}", &*sema as *const _ as usize);
    semihosting::println!("REPRO control ok");
    let ok = sema.acquire_timeout::<InsertToEnd>(Tick(1));
    semihosting::println!("REPRO after ok={}", ok);
}
