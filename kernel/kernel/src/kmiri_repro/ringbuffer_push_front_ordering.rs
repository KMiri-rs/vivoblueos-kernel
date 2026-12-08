// Writer::push_front_done (ringbuffer.rs:397-406) Release-stores `start`,
// but Reader::pop_buf (ringbuffer.rs:471-478) Acquire-loads `end` (never
// stored by push_front_done) and Relaxed-loads `start`. When the Relaxed load
// sees the new start, pop_one reads the byte the producer wrote with no
// happens-before edge: a data race.
extern crate alloc;
use alloc::sync::Arc;
use blueos_infra::ringbuffer::BoxedRingBuffer;
use blueos_test_macro::test;
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

#[test]
fn poc1_push_front_done_vs_pop_one() {
    let rb = Arc::new(BoxedRingBuffer::new(8));
    let rb2 = rb.clone();
    let ready = Arc::new(AtomicUsize::new(0));
    let go = Arc::new(AtomicBool::new(false));
    let done = Arc::new(AtomicBool::new(false));
    let produced = Arc::new(AtomicUsize::new(0));
    let writer_cpu = Arc::new(AtomicUsize::new(usize::MAX));
    let r2 = ready.clone();
    let g2 = go.clone();
    let d2 = done.clone();
    let p2 = produced.clone();
    let wc = writer_cpu.clone();
    let parent_cpu = crate::arch::current_cpu_id();
    semihosting::println!(
        "REPRO evidence capacity={} reader_cpu={}",
        rb.capacity(),
        parent_cpu
    );
    crate::thread::spawn(move || {
        // Give the scheduler a chance to move this writer off the reader's
        // hart; the claim is a two-hart race.
        let mut spins = 0usize;
        while crate::arch::current_cpu_id() == parent_cpu && spins < 200_000 {
            crate::scheduler::yield_me();
            spins += 1;
        }
        wc.store(crate::arch::current_cpu_id(), Ordering::Relaxed);
        r2.fetch_add(1, Ordering::Release);
        while !g2.load(Ordering::Acquire) {
            crate::scheduler::yield_me();
        }
        // SAFETY: only one writer exists (this thread).
        let mut w = unsafe { rb2.writer() };
        for _ in 0..4000 {
            let bufs = w.push_bufs();
            if bufs[0].1 == 0 {
                crate::scheduler::yield_me();
                continue;
            }
            // Write the byte that push_front_done(1) will publish: the last
            // free byte, i.e. physical offset (start - 1).
            // SAFETY: bufs[0] is the free region of a live 8-byte buffer and
            // bufs[0].1 >= 1, so index bufs[0].1 - 1 is in bounds.
            unsafe { *bufs[0].0.add(bufs[0].1 - 1) = 0x5a };
            w.push_front_done(1);
            p2.fetch_add(1, Ordering::Relaxed);
        }
        d2.store(true, Ordering::Release);
    })
    .unwrap();
    while ready.load(Ordering::Acquire) != 1 {
        crate::scheduler::yield_me();
    }
    semihosting::println!(
        "REPRO evidence writer_cpu={} reader_cpu={}",
        writer_cpu.load(Ordering::Relaxed),
        parent_cpu
    );
    semihosting::println!("REPRO trigger");
    go.store(true, Ordering::Release);
    // SAFETY: only one reader exists (this thread).
    let mut r = unsafe { rb.reader() };
    let mut consumed = 0usize;
    loop {
        match r.pop_one() {
            Some(_) => {
                consumed += 1;
            }
            None => {
                if done.load(Ordering::Acquire) {
                    break;
                }
                crate::scheduler::yield_me();
            }
        }
    }
    semihosting::println!(
        "REPRO evidence produced={} consumed={}",
        produced.load(Ordering::Relaxed),
        consumed
    );
    semihosting::println!("REPRO after");
}

// Control: the same shape, but the producer publishes through push_done (a
// Release store of `end`, ringbuffer.rs:386-394), which the reader Acquire-loads.
#[test]
fn control1_push_done_protocol() {
    let rb = Arc::new(BoxedRingBuffer::new(8));
    let rb2 = rb.clone();
    let ready = Arc::new(AtomicUsize::new(0));
    let go = Arc::new(AtomicBool::new(false));
    let done = Arc::new(AtomicBool::new(false));
    let produced = Arc::new(AtomicUsize::new(0));
    let writer_cpu = Arc::new(AtomicUsize::new(usize::MAX));
    let r2 = ready.clone();
    let g2 = go.clone();
    let d2 = done.clone();
    let p2 = produced.clone();
    let wc = writer_cpu.clone();
    semihosting::println!(
        "REPRO evidence capacity={} reader_cpu={}",
        rb.capacity(),
        crate::arch::current_cpu_id()
    );
    crate::thread::spawn(move || {
        wc.store(crate::arch::current_cpu_id(), Ordering::Relaxed);
        r2.fetch_add(1, Ordering::Release);
        while !g2.load(Ordering::Acquire) {
            crate::scheduler::yield_me();
        }
        // SAFETY: only one writer exists (this thread).
        let mut w = unsafe { rb2.writer() };
        for _ in 0..4000 {
            if w.push_one(0x5a) {
                p2.fetch_add(1, Ordering::Relaxed);
            } else {
                crate::scheduler::yield_me();
            }
        }
        d2.store(true, Ordering::Release);
    })
    .unwrap();
    while ready.load(Ordering::Acquire) != 1 {
        crate::scheduler::yield_me();
    }
    semihosting::println!(
        "REPRO evidence writer_cpu={} reader_cpu={}",
        writer_cpu.load(Ordering::Relaxed),
        crate::arch::current_cpu_id()
    );
    semihosting::println!("REPRO control trigger");
    go.store(true, Ordering::Release);
    // SAFETY: only one reader exists (this thread).
    let mut r = unsafe { rb.reader() };
    let mut consumed = 0usize;
    loop {
        match r.pop_one() {
            Some(_) => consumed += 1,
            None => {
                if done.load(Ordering::Acquire) {
                    break;
                }
                crate::scheduler::yield_me();
            }
        }
    }
    semihosting::println!(
        "REPRO control ok produced={} consumed={}",
        produced.load(Ordering::Relaxed),
        consumed
    );
}
