use blueos_test_macro::test;
// signal() (libs/librs/src/signal/mod.rs:144-155) builds a sigaction,
// hands a MaybeUninit sigaction to the RtSigAction syscall as `oact` and then
// calls assume_init() on it (line 154). The kernel's signalaction handler is a
// stub that returns 0 without writing a byte through oact.
extern "C" fn repro_handler(_: libc::c_int) {}

// The claim's trigger: signal() is a *safe* `pub extern "C" fn`, so the caller
// needs no unsafe block. A valid signal number and a valid handler.
#[test]
fn poc1_signal_assume_init() {
    semihosting::println!("REPRO trigger signal(SIGUSR1, handler)");
    let old = crate::signal::signal(crate::signal::SIGUSR1 as libc::c_int, Some(repro_handler));
    semihosting::println!("REPRO after signal");
    // Using the returned handler reads the value that assume_init produced.
    semihosting::println!("REPRO evidence old_is_some={}", old.is_some());
    match old {
        Some(f) => semihosting::println!("REPRO evidence old_fn={:#x}", f as usize),
        None => semihosting::println!("REPRO evidence old_fn=none"),
    }
}

// Control: the same syscall with oact = NULL, so no uninitialized sigaction is
// read back. This is the part of signal() that is fine.
#[test]
fn control1_sigaction_null_oact() {
    let sa = crate::signal::sigaction {
        sa_handler: Some(repro_handler),
        sa_flags: crate::signal::SA_RESTART as _,
        sa_restorer: None,
        sa_mask: Default::default(),
    };
    semihosting::println!("REPRO trigger control sigaction(oact=NULL)");
    // SAFETY: `sig` is a valid catchable signal, `act` points to a fully
    // initialized sigaction, `oact` is NULL, which the POSIX sigaction contract
    // allows.
    let r = unsafe { crate::signal::sigaction(crate::signal::SIGUSR1 as libc::c_int, &sa, core::ptr::null_mut()) };
    semihosting::println!("REPRO after control r={}", r);
    semihosting::println!("REPRO control ok");
}
