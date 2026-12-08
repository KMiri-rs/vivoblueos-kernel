use blueos_test_macro::test;
// pthread_rwlock_rdlock (libs/librs/src/pthread.rs:734-737) casts the
// caller's *mut pthread_rwlock_t to *mut RsRwLock and does an 8-byte atomic
// on it. The claim says the libc object is 4 bytes, so the atomic runs past
// the object.
//
// The BlueOS libc declares __SIZEOF_PTHREAD_RWLOCK_T = 4, but the type is
// `#[repr(align(8))] struct pthread_rwlock_t { size: [u8; 4] }`, whose
// size_of is 8: the tail padding is part of every real object. librs's own
// check_type_consistency test compares size_of::<pthread_rwlock_t>() with
// size_of::<RsRwLock>() (pthread.rs:1012-1013).

// The claim's trigger: a real pthread_rwlock_t, the static initializer, and a
// normal rdlock call.
#[test]
fn poc1_rwlock_rdlock() {
    semihosting::println!(
        "REPRO evidence rwlock_size={} rwlock_align={}",
        core::mem::size_of::<libc::pthread_rwlock_t>(),
        core::mem::align_of::<libc::pthread_rwlock_t>()
    );
    let mut rw: libc::pthread_rwlock_t = libc::PTHREAD_RWLOCK_INITIALIZER;
    semihosting::println!("REPRO trigger pthread_rwlock_rdlock");
    let r = crate::pthread::pthread_rwlock_rdlock(&mut rw);
    semihosting::println!("REPRO after rdlock r={}", r);
}

// The same cast through the other exported entry point.
#[test]
fn poc2_rwlock_tryrdlock() {
    let mut rw: libc::pthread_rwlock_t = libc::PTHREAD_RWLOCK_INITIALIZER;
    semihosting::println!("REPRO trigger pthread_rwlock_tryrdlock");
    let r = crate::pthread::pthread_rwlock_tryrdlock(&mut rw);
    semihosting::println!("REPRO after tryrdlock r={}", r);
    semihosting::println!(
        "REPRO evidence rsrwlock_size={}",
        core::mem::size_of::<crate::sync::rwlock::Rwlock>()
    );
}
