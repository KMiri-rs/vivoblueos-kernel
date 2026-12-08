// SocketAddress::from_ptr accepts addrlen == size_of::<libc::sockaddr>()
// (16 bytes on this target) and SocketAddress::create_ip_endpoint then forms a
// family-specific reference over it. On this target sa_family_t is u8, so
// SocketAddressV4 is 16 bytes (the AF_INET member of the claim does not go out
// of bounds), while SocketAddressV6 is 32 bytes and reads sin6_addr at
// offset 8..24, past a 16-byte object.
extern crate alloc;
use alloc::alloc::Layout;
use blueos_test_macro::test;

fn udp_socket(domain: i32) -> i32 {
    let fd = crate::net::syscalls::socket(domain, libc::SOCK_DGRAM, 0);
    assert!(fd >= 0, "socket() -> {}", fd);
    fd
}

// SAFETY: `layout` has a non-zero size and a power-of-two alignment; the
// caller checks the result for null.
fn aligned_bytes(size: usize) -> (*mut u8, Layout) {
    let layout = Layout::from_size_align(size, 8).unwrap();
    let p = unsafe { alloc::alloc::alloc(layout) };
    assert!(!p.is_null(), "allocation of {} bytes failed", size);
    (p, layout)
}

#[test]
fn poc1_short_sockaddr_in6_oob() {
    let fd = udp_socket(libc::AF_INET6);
    let (p, layout) = aligned_bytes(16);
    // libc::sockaddr on this target: { sa_len: u8, sa_family: u8, sa_data: [c_char; 14] }.
    // SAFETY: p..p+16 is one live allocation of 16 bytes.
    unsafe {
        core::ptr::write_bytes(p, 0, 16);
        // SAFETY: offset 1 is inside the same allocation.
        p.add(1).write(libc::AF_INET6 as u8);
    }
    semihosting::println!(
        "REPRO evidence alloc=16 align=8 addrlen=16 family=AF_INET6 sockaddr_in6_size={}",
        core::mem::size_of::<crate::net::types::SocketAddressV6>()
    );
    semihosting::println!("REPRO trigger");
    let r = crate::net::syscalls::bind(fd, p as *const libc::sockaddr, 16);
    semihosting::println!("REPRO after bind={}", r);
    // SAFETY: the block was allocated with this exact layout.
    unsafe { alloc::alloc::dealloc(p, layout) };
    crate::vfs::syscalls::close(fd);
}

// The AF_INET member: on this target SocketAddressV4 is 16 bytes, so the
// reference the kernel forms stays inside the 16-byte object. This is the
// glm/B04-02 half of the cluster and is expected to stay clean.
#[test]
fn poc2_short_sockaddr_in_clean() {
    let fd = udp_socket(libc::AF_INET);
    let (p, layout) = aligned_bytes(16);
    // SAFETY: p..p+16 is one live allocation of 16 bytes.
    unsafe {
        core::ptr::write_bytes(p, 0, 16);
        // SAFETY: offset 1 is inside the same allocation.
        p.add(1).write(libc::AF_INET as u8);
    }
    semihosting::println!(
        "REPRO evidence alloc=16 align=8 addrlen=16 family=AF_INET sockaddr_in_size={}",
        core::mem::size_of::<crate::net::types::SocketAddressV4>()
    );
    semihosting::println!("REPRO control trigger");
    let r = crate::net::syscalls::bind(fd, p as *const libc::sockaddr, 16);
    semihosting::println!("REPRO control ok bind={}", r);
    // SAFETY: the block was allocated with this exact layout.
    unsafe { alloc::alloc::dealloc(p, layout) };
    crate::vfs::syscalls::close(fd);
}

// Control: the same AF_INET6 call with 32 bytes behind the pointer, so the
// 32-byte reference the kernel forms stays inside the allocation.
#[test]
fn control1_full_sockaddr_in6() {
    let fd = udp_socket(libc::AF_INET6);
    let (p, layout) = aligned_bytes(32);
    // SAFETY: p..p+32 is one live allocation of 32 bytes.
    unsafe {
        core::ptr::write_bytes(p, 0, 32);
        // SAFETY: offset 1 is inside the same allocation.
        p.add(1).write(libc::AF_INET6 as u8);
    }
    semihosting::println!("REPRO evidence alloc=32 align=8 addrlen=16 family=AF_INET6");
    semihosting::println!("REPRO control trigger");
    let r = crate::net::syscalls::bind(fd, p as *const libc::sockaddr, 16);
    semihosting::println!("REPRO control ok bind={}", r);
    // SAFETY: the block was allocated with this exact layout.
    unsafe { alloc::alloc::dealloc(p, layout) };
    crate::vfs::syscalls::close(fd);
}
