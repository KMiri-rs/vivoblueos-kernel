// Writer::push_front_done (ringbuffer.rs:397-407) moves start backwards
// by n without writing those bytes; with n = 1 on an empty buffer it publishes
// one byte that was never initialized, and the reader reads it (pop_one,
// ringbuffer.rs:440-450 -> 455-458).
extern crate alloc;
use blueos_infra::ringbuffer::BoxedRingBuffer;
use blueos_test_macro::test;

#[test]
fn poc1_push_front_done_unwritten_byte() {
    let rb = BoxedRingBuffer::new(8);
    // SAFETY: BoxedRingBuffer::writer documents "only one writer can exist at
    // a time"; this is the only writer.
    let mut w = unsafe { rb.writer() };
    semihosting::println!("REPRO evidence empty={}", w.is_empty());
    semihosting::println!("REPRO trigger");
    w.push_front_done(1);
    drop(w);
    // SAFETY: BoxedRingBuffer::reader documents "only one reader can exist at
    // a time"; this is the only reader.
    let mut r = unsafe { rb.reader() };
    let b = r.pop_one();
    semihosting::println!("REPRO after pop_one_is_some={}", b.is_some());
    let _ = b.unwrap() ^ 0xff;
}

// Control: the byte is written by push_one before it is read.
#[test]
fn control1_pop_initialized_byte() {
    let rb = BoxedRingBuffer::new(8);
    // SAFETY: single writer, as documented.
    let mut w = unsafe { rb.writer() };
    assert!(w.push_one(0x5a));
    drop(w);
    // SAFETY: single reader, as documented.
    let mut r = unsafe { rb.reader() };
    semihosting::println!("REPRO control ok");
    let b = r.pop_one();
    semihosting::println!("REPRO evidence pop_one={:?}", b);
    semihosting::println!("REPRO after");
}
