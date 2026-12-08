// gai_strerror (net/netdb.rs:41) builds a local CString and returns
// err.as_ptr() (lines 42-43); the CString is dropped at the end of the
// function, so the caller gets a pointer into freed memory.
use crate::println;
use blueos_test_macro::test;

#[test]
fn poc1_gai_strerror_read() {
    println!("REPRO trigger gai_strerror(1)");
    // SAFETY: gai_strerror's documented precondition is only that errcode is
    // a valid c_int (a getaddrinfo error code); 1 is a valid value.
    let p = unsafe { crate::net::netdb::gai_strerror(1) };
    println!("REPRO evidence returned_ptr={:p}", p);
    // SAFETY: gai_strerror documents that the returned pointer addresses a
    // NUL-terminated error string; reading it is the function's only use.
    let first = unsafe { *p };
    println!("REPRO after first_byte={}", first);
}

#[test]
fn control1_gai_strerror_no_read() {
    println!("REPRO control ok before gai_strerror(1)");
    // SAFETY: same as poc1; the pointer is not dereferenced here.
    let p = unsafe { crate::net::netdb::gai_strerror(1) };
    println!("REPRO control ok after returned_ptr={:p} (not read)", p);
}

// Same trigger, but the read happens inside librs itself: strlen (string.rs
// :136-138, NullTerminated::new(s).count()) loads the first byte of the
// returned string, so the UB frame is in the library, not in this test.
#[test]
fn poc2_gai_strerror_strlen() {
    println!("REPRO trigger gai_strerror(1) then strlen(p)");
    // SAFETY: 1 is a valid c_int; gai_strerror's contract (POSIX) is that the
    // result is a readable NUL-terminated string the caller must not free.
    let p = unsafe { crate::net::netdb::gai_strerror(1) };
    println!("REPRO evidence returned_ptr={:p}", p);
    // SAFETY: p is the string gai_strerror just returned; strlen's documented
    // precondition is exactly such a pointer.
    let n = unsafe { crate::string::strlen(p) };
    println!("REPRO after strlen={}", n);
}
