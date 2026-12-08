use blueos_test_macro::test;
// strerror (libs/librs/src/string.rs:144) formats into `static mut
// STRERROR_BUF: [u8; 256]` with plain stores, and strerror_r (string.rs:162)
// calls strerror and then copies that buffer out. Two threads calling
// strerror_r therefore write the same static without any synchronization.
//
// POSIX requires the XSI strerror_r to be thread-safe, so two concurrent
// calls with distinct, writable output buffers are legal.

// The claim's trigger: two threads, distinct errnos, distinct buffers.
static REPRO_THREAD: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);

#[test(thread = 2)]
fn poc1_two_threads_strerror_r() {
    let idx = crate::pthread::pthread_self() as usize;
    let n = REPRO_THREAD.fetch_add(1, core::sync::atomic::Ordering::SeqCst);
    let mut buf = [0u8; 256];
    let e = if n == 0 { libc::ENOENT } else { libc::EIO };
    semihosting::println!(
        "REPRO evidence thread={} tid={:?} errno={}",
        idx,
        crate::pthread::pthread_self(),
        e
    );
    semihosting::println!("REPRO trigger thread={} strerror_r", idx);
    for _ in 0..300 {
        // SAFETY: `e` is a defined errno, `buf` is a writable 256-byte object
        // and buflen is its length, which is what POSIX strerror_r requires.
        let r = unsafe {
            crate::string::strerror_r(e, buf.as_mut_ptr() as *mut libc::c_char, buf.len())
        };
        if r != 0 {
            semihosting::println!("REPRO evidence thread={} r={}", idx, r);
        }
        blueos::scheduler::yield_me();
    }
    semihosting::println!("REPRO after thread={}", idx);
}

// Control: the same two messages, one thread, so the static buffer is never
// written by two threads at once.
#[test]
fn control1_single_thread_strerror_r() {
    let mut buf = [0u8; 256];
    for e in [libc::ENOENT, libc::EIO] {
        // SAFETY: as above.
        let r = unsafe {
            crate::string::strerror_r(e, buf.as_mut_ptr() as *mut libc::c_char, buf.len())
        };
        // SAFETY: buf holds a NUL-terminated message after a successful call.
        let len = unsafe { crate::string::strlen(buf.as_ptr() as *const libc::c_char) };
        semihosting::println!("REPRO evidence errno={} r={} len={}", e, r, len);
    }
    semihosting::println!("REPRO control ok");
}
