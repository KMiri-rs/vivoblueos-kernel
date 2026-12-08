// Storage::as_slice exposes an uninitialized allocation as &[u8]
// (storage.rs:83); from_raw_parts requires initialized elements.
extern crate alloc;
use blueos_infra::storage::Storage;
use blueos_test_macro::test;
use core::alloc::Layout;

#[test]
fn poc1_as_slice_uninitialized() {
    let layout = Layout::from_size_align(16, 1).unwrap();
    let s = Storage::from_layout(layout);
    semihosting::println!(
        "REPRO evidence base={:#x} size={}",
        s.base() as usize,
        s.size()
    );
    semihosting::println!("REPRO trigger");
    let b = s.as_slice()[0];
    semihosting::println!("REPRO after byte={}", b);
}

// Control: the same allocation, fully initialized before as_slice.
#[test]
fn control1_as_slice_initialized() {
    let layout = Layout::from_size_align(16, 1).unwrap();
    let mut s = Storage::from_layout(layout);
    // SAFETY: base points at a live allocation of s.size() bytes.
    unsafe { core::ptr::write_bytes(s.base(), 0, s.size()) };
    semihosting::println!(
        "REPRO evidence base={:#x} size={}",
        s.base() as usize,
        s.size()
    );
    semihosting::println!("REPRO control ok");
    let b = s.as_slice()[0];
    semihosting::println!("REPRO after byte={}", b);
}
