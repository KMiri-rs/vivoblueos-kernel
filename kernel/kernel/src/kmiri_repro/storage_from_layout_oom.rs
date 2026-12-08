// Storage::from_layout keeps a null base when alloc fails; as_slice and
// Drop then use that null pointer (storage.rs:34, :83, :96).
extern crate alloc;
use blueos_infra::storage::Storage;
use blueos_test_macro::test;
use core::alloc::Layout;

fn oom_layout() -> Layout {
    // 1 GiB: larger than the board's pool, so KernelAllocator::alloc returns
    // null without a size overflow.
    Layout::from_size_align(1 << 30, 1).unwrap()
}

#[test]
fn poc1_from_layout_oom_drop() {
    let layout = oom_layout();
    semihosting::println!("REPRO evidence request_size={:#x}", layout.size());
    semihosting::println!("REPRO trigger");
    let s = Storage::from_layout(layout);
    semihosting::println!(
        "REPRO evidence base={:#x} size={:#x}",
        s.base() as usize,
        s.size()
    );
    semihosting::println!("REPRO after");
    drop(s);
}

#[test]
fn poc2_from_layout_oom_as_slice() {
    let layout = oom_layout();
    let s = Storage::from_layout(layout);
    semihosting::println!("REPRO evidence base={:#x}", s.base() as usize);
    semihosting::println!("REPRO trigger");
    let b = s.as_slice()[0];
    semihosting::println!("REPRO after byte={}", b);
}

// Control: a small layout, so from_layout gets a real allocation.
#[test]
fn control1_from_layout_small() {
    let layout = Layout::from_size_align(64, 1).unwrap();
    semihosting::println!("REPRO control ok");
    let s = Storage::from_layout(layout);
    semihosting::println!(
        "REPRO after base={:#x} size={}",
        s.base() as usize,
        s.size()
    );
}
