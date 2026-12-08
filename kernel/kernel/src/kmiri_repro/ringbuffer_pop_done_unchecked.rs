// Reader::pop_done (ringbuffer.rs:550-564) adds any n to start with a
// single wrap, so a large n leaves start outside [0, 2*len); the next pop_buf
// then does buf.add(start) past the allocation (ringbuffer.rs:498).
extern crate alloc;
use blueos_infra::ringbuffer::BoxedRingBuffer;
use blueos_test_macro::test;

#[test]
fn poc1_pop_done_out_of_range() {
    let rb = BoxedRingBuffer::new(8);
    // SAFETY: BoxedRingBuffer::writer documents "only one writer can exist at
    // a time"; this is the only writer.
    let mut w = unsafe { rb.writer() };
    w.push_done(42);
    drop(w);
    // SAFETY: BoxedRingBuffer::reader documents "only one reader can exist at
    // a time"; this is the only reader.
    let mut r = unsafe { rb.reader() };
    semihosting::println!("REPRO evidence len={}", rb.capacity());
    semihosting::println!("REPRO trigger");
    r.pop_done(41);
    let s = r.pop_slice();
    semihosting::println!("REPRO after pop_slice len={}", s.len());
    let _ = s[0];
}

// Control: the same calls with n inside the buffer.
#[test]
fn control1_pop_done_in_range() {
    let rb = BoxedRingBuffer::new(8);
    // SAFETY: single writer, as documented.
    let mut w = unsafe { rb.writer() };
    assert_eq!(
        w.push(|b| {
            b[0] = 1;
            b[1] = 2;
            2
        }),
        2
    );
    drop(w);
    // SAFETY: single reader, as documented.
    let mut r = unsafe { rb.reader() };
    r.pop_done(1);
    semihosting::println!("REPRO control ok");
    let s = r.pop_slice();
    semihosting::println!("REPRO evidence len={}", s.len());
    let _ = s[0];
    semihosting::println!("REPRO after");
}
