// stdio::init (libs/librs/src/stdio/mod.rs:869) is a safe `pub fn`
// that stores `default_stdin().get()` etc. into the `static mut
// stdin/stdout/stderr` (stdio/mod.rs:873-875; default.rs:85-90) with plain
// stores:
//
//     pub fn init() {
//         unsafe {
//             stdin = default_stdin().get();
//             stdout = default_stdout().get();
//             stderr = default_stderr().get();
//         }
//     }
//
// Two threads calling it write the same static mut with no atomic, lock or
// other happens-before. The second shape of the same hole, overlapping
// `&mut FILE` from `GlobalFile::get` (default.rs:47) and from `printf`'s
// `&mut *stdout` (stdio/mod.rs:786), is aliasing-only and cannot be checked
// here (tb/sb do not pass boot).
use blueos_test_macro::test;

// The claim's trigger: two threads, each calling the safe init().
#[test(thread = 2)]
fn poc1_two_threads_init() {
    let tid = crate::pthread::pthread_self();
    semihosting::println!("REPRO evidence thread={:?} entered the init loop", tid);
    semihosting::println!("REPRO trigger two threads call stdio::init()");
    for _ in 0..400 {
        crate::stdio::init();
        // Give the other thread a chance to run inside the same window.
        blueos::scheduler::yield_me();
    }
    semihosting::println!("REPRO after thread={:?} finished 400 init() calls", tid);
}

// Control: one thread, the same number of init() calls.
#[test]
fn control1_one_thread_init() {
    semihosting::println!("REPRO control ok before init()");
    for _ in 0..400 {
        crate::stdio::init();
    }
    semihosting::println!("REPRO control ok after 400 init() calls");
}
