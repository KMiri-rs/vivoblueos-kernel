// MessageQueue::new(node_size, node_count, buf) derives the ring length
// from align_up_size(node_size, 8) + 8 per node (mqueue.rs:90-92), while the
// caller's buffer is sized by the documented (msg_size + 8) * count formula.
// For msg_size = 5 the ring is 80 bytes and the documented buffer is 65.
extern crate alloc;
use alloc::vec;
use blueos_test_macro::test;

use crate::{
    support::align_up_size,
    sync::mqueue::{MessageQueue, SendMode},
    time::Tick,
};

// The documented buffer size, as the CMSIS adapter checks it.
fn documented_size(node_size: usize, node_count: u32) -> usize {
    (node_size + core::mem::size_of::<usize>()) * node_count as usize
}

// The ring the queue actually installs (mqueue.rs:90-92).
fn ring_size(node_size: usize, node_count: u32) -> usize {
    let per_node = align_up_size(node_size, core::mem::size_of::<usize>())
        + core::mem::size_of::<usize>();
    per_node * node_count as usize
}

// Send the documented number of messages: the last node is written past the
// end of the caller's buffer.
#[test]
fn poc1_short_buffer_send() {
    let node_size = 5usize;
    let node_count = 5u32;
    let doc = documented_size(node_size, node_count);
    let ring = ring_size(node_size, node_count);
    let mut buf = vec![0u8; doc];
    let p = buf.as_mut_ptr();
    semihosting::println!(
        "REPRO evidence buf_len={} ring_len={} node_size={}",
        doc,
        ring,
        node_size
    );
    let q = MessageQueue::create(node_size, node_count, p).unwrap();
    q.init();
    semihosting::println!("REPRO evidence inited=1");
    semihosting::println!("REPRO trigger");
    let msg = [0xAAu8; 5];
    for i in 0..node_count {
        let r = q.send(&msg, node_size, Tick::MAX, SendMode::Normal);
        semihosting::println!("REPRO evidence send{}={}", i, r.is_ok());
    }
    semihosting::println!("REPRO after");
    drop(q);
    drop(buf);
}

// Control: a buffer as large as the ring the queue installs.
#[test]
fn control1_full_size_buffer_send() {
    let node_size = 5usize;
    let node_count = 5u32;
    let ring = ring_size(node_size, node_count);
    let mut buf = vec![0u8; ring];
    let p = buf.as_mut_ptr();
    semihosting::println!("REPRO evidence buf_len={}", ring);
    semihosting::println!("REPRO control ok");
    let q = MessageQueue::create(node_size, node_count, p).unwrap();
    q.init();
    let msg = [0xAAu8; 5];
    for i in 0..node_count {
        let r = q.send(&msg, node_size, Tick::MAX, SendMode::Normal);
        semihosting::println!("REPRO evidence send{}={}", i, r.is_ok());
    }
    semihosting::println!("REPRO after");
    drop(q);
    drop(buf);
}
