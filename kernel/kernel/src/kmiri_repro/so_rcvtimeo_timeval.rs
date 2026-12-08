// SO_RCVTIMEO reads the user's libc::timeval as two i64 fields, so the
// 4 bytes of padding after the 32-bit tv_usec are loaded as part of tv_usec.
extern crate alloc;
use blueos_test_macro::test;
use core::{ffi::c_void, mem::size_of};

use crate::{
    net::syscalls::{setsockopt, socket},
    vfs::syscalls,
};
use libc::{AF_INET, SOCK_STREAM, SO_RCVTIMEO, SOL_SOCKET, socklen_t};

#[test]
fn poc1_setsockopt_timeval_padding() {
    let fd = socket(AF_INET, SOCK_STREAM, 0);
    assert!(fd >= 0, "socket -> {}", fd);
    // Struct literal: fields are initialized, the padding byte range is not.
    let tv = libc::timeval {
        tv_sec: 0,
        tv_usec: 500_000,
    };
    semihosting::println!("REPRO evidence fd={}", fd);
    semihosting::println!("REPRO evidence size_of_timeval={}", size_of::<libc::timeval>());
    semihosting::println!("REPRO trigger");
    let r = setsockopt(
        fd,
        SOL_SOCKET,
        SO_RCVTIMEO,
        &tv as *const _ as *const c_void,
        size_of::<libc::timeval>() as socklen_t,
    );
    semihosting::println!("REPRO after ret={}", r);
    syscalls::close(fd);
}

// Control: the same call with a fully initialized 16-byte timeval image
// (tv_sec = 0, tv_usec = 500000, padding bytes initialized to zero).
#[test]
fn control1_setsockopt_initialized_bytes() {
    let fd = socket(AF_INET, SOCK_STREAM, 0);
    assert!(fd >= 0, "socket -> {}", fd);
    let mut buf = [0u8; 16];
    buf[8..12].copy_from_slice(&500_000u32.to_ne_bytes());
    semihosting::println!("REPRO evidence fd={}", fd);
    semihosting::println!("REPRO evidence size_of_timeval={}", size_of::<libc::timeval>());
    semihosting::println!("REPRO control ok");
    let r = setsockopt(
        fd,
        SOL_SOCKET,
        SO_RCVTIMEO,
        buf.as_ptr() as *const c_void,
        16 as socklen_t,
    );
    semihosting::println!("REPRO after ret={}", r);
    syscalls::close(fd);
}
