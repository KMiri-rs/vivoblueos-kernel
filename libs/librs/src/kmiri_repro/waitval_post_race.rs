use blueos_test_macro::test;
// Waitval::post (libs/librs/src/sync/waitval.rs:44) is a safe `pub fn`
// that writes the value cell with a plain non-atomic store. The only thing
// that says "do not call this twice / from two threads" is a comment, so two
// safe calls race on the same UnsafeCell.
use crate::sync::waitval::Waitval;

static REPRO_W: Waitval<u64> = Waitval::new();

// The claim's trigger: one Waitval shared by two kernel threads, both in
// post() at the same time. No unsafe code anywhere in the caller.
#[test(thread = 2)]
fn poc1_two_threads_post() {
    let idx = crate::pthread::pthread_self() as usize;
    semihosting::println!(
        "REPRO evidence thread={} tid={:?}",
        idx,
        crate::pthread::pthread_self()
    );
    semihosting::println!("REPRO trigger thread={} post", idx);
    for i in 0..2000u64 {
        REPRO_W.post(i);
        if i % 16 == 0 {
            blueos::scheduler::yield_me();
        }
    }
    semihosting::println!("REPRO after thread={}", idx);
}

// Control: the same Waitval, one thread, one post, then wait(). The
// Release store in post and the Acquire load in wait order the two accesses,
// so nothing races.
#[test]
fn control1_single_thread_post() {
    let v = Waitval::new();
    semihosting::println!("REPRO trigger control post+wait");
    v.post(7u64);
    let r = v.wait();
    semihosting::println!("REPRO evidence value={}", *r);
    semihosting::println!("REPRO after control");
    semihosting::println!("REPRO control ok");
}
