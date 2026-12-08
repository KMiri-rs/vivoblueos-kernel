use blueos_test_macro::test;
// sigwait() (libs/librs/src/signal/mod.rs:192-201) calls sigtimedwait
// with a MaybeUninit siginfo_t and then assume_init()s it (line 197). The
// kernel's sigtimedwait handler is a stub that returns 0 without writing
// through the info pointer.
//
// Note: the sigset helpers have their own, independent UB on this target:
// `type SigSet = u64` (signal/mod.rs:29) but `sigset_t` is `c_ulong`, 4 bytes
// on BlueOS (BlueOS uses a 32-bit long), so sigemptyset/sigaddset do
// `(set as *mut SigSet).as_mut()` (signal/mod.rs:110) and create a dangling
// &mut u64. The PoCs below therefore build the set directly with the bit
// pattern sigaddset produces (`*set |= 1 << (signo - 1)`); poc2 keeps the
// conforming sigemptyset/sigaddset spelling to show that earlier UB.

// The claim's trigger: a valid signal set and a valid out-pointer. The stub
// returns success (0) for every set, so sigwait returns as if a signal of the
// set were pending.
#[test]
fn poc1_sigwait_assume_init() {
    let mut set: libc::sigset_t = 0;
    set |= 1 << (crate::signal::SIGUSR1 - 1);
    let mut sig: libc::c_int = 0;
    semihosting::println!("REPRO trigger sigwait(set={{SIGUSR1}}, &sig)");
    // SAFETY: `set` holds a valid signal set and `sig` points to a live c_int,
    // exactly what POSIX sigwait requires.
    let r = unsafe { crate::signal::sigwait(&set, &mut sig) };
    semihosting::println!("REPRO after sigwait r={}", r);
    semihosting::println!("REPRO evidence sig={}", sig);
}

// Control: the same syscall with info = NULL, so nothing reads an
// uninitialized siginfo_t back.
#[test]
fn control1_sigtimedwait_null_info() {
    let mut set: libc::sigset_t = 0;
    set |= 1 << (crate::signal::SIGUSR1 - 1);
    semihosting::println!("REPRO trigger control sigtimedwait(info=NULL)");
    // SAFETY: valid set, NULL info and NULL timeout are accepted by POSIX.
    let r = unsafe {
        crate::signal::sigtimedwait(&set, core::ptr::null_mut(), core::ptr::null())
    };
    semihosting::println!("REPRO after control r={}", r);
    semihosting::println!("REPRO control ok");
}

// The conforming spelling of the trigger (sigemptyset + sigaddset). It stops
// earlier, inside sigemptyset, on the independent `SigSet` bug; kept so the
// grader can see that path too.
#[test]
fn poc2_sigwait_via_sigaddset() {
    let mut set: libc::sigset_t = 0;
    // SAFETY: `set` is a live sigset_t; this is the documented way to build a
    // signal set.
    unsafe {
        crate::signal::sigemptyset(&mut set);
        crate::signal::sigaddset(&mut set, crate::signal::SIGUSR1 as libc::c_int);
    }
    let mut sig: libc::c_int = 0;
    semihosting::println!("REPRO trigger sigwait via sigemptyset/sigaddset");
    // SAFETY: valid set and a live out-pointer.
    let r = unsafe { crate::signal::sigwait(&set, &mut sig) };
    semihosting::println!("REPRO after sigwait r={}", r);
}
