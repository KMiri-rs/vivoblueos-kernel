// MessageQueue::send obtains `dst: &mut [u8]` from Writer::push_slice
// (mqueue.rs:276) and then writes a usize through dst.as_ptr() (mqueue.rs:278)
// while that slice is live. The cluster's UB kind is the aliasing-model
// violation; poc1 is that trigger. poc2 reaches the same line with a
// misaligned store (a different UB kind at the same line).
extern crate alloc;
use alloc::alloc::Layout;
use blueos_test_macro::test;
use crate::{
    sync::mqueue::{MessageQueue, SendMode},
    time::Tick,
};

#[test]
fn poc1_send_through_as_ptr() {
    let mq = MessageQueue::new(8, 1, core::ptr::null_mut()).expect("queue");
    mq.init();
    semihosting::println!("REPRO evidence node_size=16 node_count=1 ring=alloc");
    semihosting::println!("REPRO trigger");
    let r = mq.send(&[0u8; 8], 8, Tick(0), SendMode::Normal);
    semihosting::println!("REPRO after send_ok={}", r.is_ok());
    drop(mq);
}

// Same line, different UB kind: the user-supplied ring buffer is 2 modulo 8,
// so *(dst.as_ptr() as *mut usize) is a misaligned store. `MessageQueue::new`
// is a safe pub fn taking a raw pointer; its type does not require alignment.
#[test]
fn poc2_send_misaligned_store() {
    let layout = Layout::from_size_align(64, 8).unwrap();
    // SAFETY: the layout is valid; allocation failure is checked.
    let p = unsafe { alloc::alloc::alloc(layout) };
    assert!(!p.is_null());
    // SAFETY: p..p+64 is one live allocation.
    unsafe { core::ptr::write_bytes(p, 0, 64) };
    // SAFETY: p is 8-aligned, so p+2 is inside the block and 2 modulo 8.
    let q = unsafe { p.add(2) };
    let mq = MessageQueue::new(8, 1, q).expect("queue");
    mq.init();
    semihosting::println!(
        "REPRO evidence buf=0x{:x} buf_mod8={}",
        q as usize,
        (q as usize) % 8
    );
    semihosting::println!("REPRO trigger");
    let r = mq.send(&[0u8; 8], 8, Tick(0), SendMode::Normal);
    semihosting::println!("REPRO after send_ok={}", r.is_ok());
    drop(mq);
    // SAFETY: the block was allocated with this exact layout.
    unsafe { alloc::alloc::dealloc(p, layout) };
}

// Control for poc2: the same user-supplied ring buffer at an 8-aligned address.
#[test]
fn control1_send_aligned_user_buffer() {
    let layout = Layout::from_size_align(64, 8).unwrap();
    // SAFETY: the layout is valid; allocation failure is checked.
    let p = unsafe { alloc::alloc::alloc(layout) };
    assert!(!p.is_null());
    // SAFETY: p..p+64 is one live allocation.
    unsafe { core::ptr::write_bytes(p, 0, 64) };
    let mq = MessageQueue::new(8, 1, p).expect("queue");
    mq.init();
    semihosting::println!(
        "REPRO evidence buf=0x{:x} buf_mod8={}",
        p as usize,
        (p as usize) % 8
    );
    semihosting::println!("REPRO control trigger");
    let r = mq.send(&[0u8; 8], 8, Tick(0), SendMode::Normal);
    semihosting::println!("REPRO control ok send_ok={}", r.is_ok());
    drop(mq);
    // SAFETY: the block was allocated with this exact layout.
    unsafe { alloc::alloc::dealloc(p, layout) };
}
