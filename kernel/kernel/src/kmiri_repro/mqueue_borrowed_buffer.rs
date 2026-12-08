// `MessageQueue::new(node_size, node_count, buf)` is a safe `pub fn`
// (mqueue.rs:80) that stores the caller's raw pointer through the safe
// `BoxedRingBuffer::new_with_mem` -> `Storage::from_raw` (ringbuffer.rs:49-54,
// storage.rs:56-57). Nothing ties the buffer's allocation to the queue, and
// `Drop` only frees `Storage::Alloc`. `send` then takes `buffer_guard.writer()`
// and `push_slice()`, which builds `slice::from_raw_parts_mut(base, len)`
// (ringbuffer.rs:290-292) over the dead stack buffer.
extern crate alloc;
use blueos_test_macro::test;

use crate::{
    sync::mqueue::{MessageQueue, SendMode},
    time::Tick,
};

#[repr(align(8))]
struct Align8([u8; 64]);

// Build the queue in a frame that returns, so the caller's buffer allocation
// ends while the queue still holds the pointer.
#[inline(never)]
fn make_queue() -> (MessageQueue, usize) {
    let mut buf = Align8([0u8; 64]);
    let base = buf.0.as_mut_ptr();
    // node_size 8, 4 nodes: per_node = align_up(8, 8) + 8 = 16, total 64.
    let q = MessageQueue::new(8, 4, base).unwrap();
    (q, base as usize)
}

#[test]
fn poc1_send_into_dead_stack_buffer() {
    let (q, base) = make_queue();
    q.init();
    semihosting::println!(
        "REPRO evidence buf_base={:#x} buf_len=64",
        base
    );
    semihosting::println!("REPRO evidence buffer_dead=1");
    semihosting::println!("REPRO trigger");
    let msg = [0x5Au8; 8];
    let r = q.send(&msg, 8, Tick::MAX, SendMode::Normal);
    semihosting::println!("REPRO after sent={}", r.is_ok());
}

// Control: the same queue and send, but the buffer is still alive in this
// frame, so the pointer names live memory.
#[test]
fn control1_send_into_live_buffer() {
    let mut buf = Align8([0u8; 64]);
    let base = buf.0.as_mut_ptr();
    semihosting::println!(
        "REPRO evidence buf_base={:#x} buf_len=64",
        base as usize
    );
    semihosting::println!("REPRO evidence buffer_dead=0");
    semihosting::println!("REPRO control ok");
    let q = MessageQueue::new(8, 4, base).unwrap();
    q.init();
    let msg = [0x5Au8; 8];
    let r = q.send(&msg, 8, Tick::MAX, SendMode::Normal);
    semihosting::println!("REPRO after sent={}", r.is_ok());
}
