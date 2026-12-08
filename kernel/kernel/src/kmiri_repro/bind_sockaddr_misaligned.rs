// SocketAddress::create_ip_endpoint casts the 1-aligned `&SocketAddress`
// to `SocketAddressV4` (align 4) and calls as_ref(), so a sockaddr placed at an
// address that is 2 modulo 4 becomes a misaligned reference.
extern crate alloc;
use alloc::alloc::Layout;
use blueos_test_macro::test;

fn udp_socket() -> i32 {
    let fd = crate::net::syscalls::socket(libc::AF_INET, libc::SOCK_DGRAM, 0);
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
fn poc1_misaligned_sockaddr() {
    let fd = udp_socket();
    let (p, layout) = aligned_bytes(64);
    // SAFETY: p is 8-aligned and p..p+64 is one live allocation.
    unsafe { core::ptr::write_bytes(p, 0, 64) };
    // SAFETY: p is 8-aligned, so p+2 is inside the block and 2 modulo 4.
    let q = unsafe { p.add(2) };
    // SAFETY: offset 1 is inside the 64-byte block.
    unsafe { q.add(1).write(libc::AF_INET as u8) };
    semihosting::println!(
        "REPRO evidence base=0x{:x} addr=0x{:x} addr_mod4={}",
        p as usize,
        q as usize,
        (q as usize) % 4
    );
    semihosting::println!("REPRO trigger");
    let r = crate::net::syscalls::bind(fd, q as *const libc::sockaddr, 20);
    semihosting::println!("REPRO after bind={}", r);
    // SAFETY: the block was allocated with this exact layout.
    unsafe { alloc::alloc::dealloc(p, layout) };
    crate::vfs::syscalls::close(fd);
}

// Control: the same 20-byte sockaddr at an 8-aligned address.
#[test]
fn control1_aligned_sockaddr() {
    let fd = udp_socket();
    let (p, layout) = aligned_bytes(64);
    // SAFETY: p..p+64 is one live allocation.
    unsafe {
        core::ptr::write_bytes(p, 0, 64);
        // SAFETY: offset 1 is inside the same allocation.
        p.add(1).write(libc::AF_INET as u8);
    }
    semihosting::println!(
        "REPRO evidence base=0x{:x} addr=0x{:x} addr_mod4={}",
        p as usize,
        p as usize,
        (p as usize) % 4
    );
    semihosting::println!("REPRO control trigger");
    let r = crate::net::syscalls::bind(fd, p as *const libc::sockaddr, 20);
    semihosting::println!("REPRO control ok bind={}", r);
    // SAFETY: the block was allocated with this exact layout.
    unsafe { alloc::alloc::dealloc(p, layout) };
    crate::vfs::syscalls::close(fd);
}
