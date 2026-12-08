// fcntl reads its variadic argument as c_ulonglong for F_SETFD, F_SETFL,
// F_DUPFD and the lock commands, whose POSIX argument is an int or a pointer.
use crate::fcntl::fcntl;
use blueos_test_macro::test;

#[test]
fn poc1_fcntl_int_arg() {
    println!("REPRO evidence arg=i32 value={}", libc::FD_CLOEXEC);
    println!("REPRO trigger fcntl(1, F_SETFD, FD_CLOEXEC) with an int");
    // SAFETY: conforming POSIX call: fd 1, F_SETFD and the int FD_CLOEXEC.
    let r = unsafe { fcntl(1, libc::F_SETFD, libc::FD_CLOEXEC) };
    println!("REPRO after fcntl -> {}", r);
}

// Same call with the argument type the wrapper reads (c_ulonglong).
#[test]
fn control1_fcntl_u64_arg() {
    println!("REPRO control ok fcntl(1, F_SETFD, 1u64)");
    println!("REPRO evidence arg=u64 value=1");
    // SAFETY: conforming POSIX call; the third argument is a c_ulonglong.
    let r = unsafe { fcntl(1, libc::F_SETFD, 1u64) };
    println!("REPRO after fcntl -> {}", r);
}
