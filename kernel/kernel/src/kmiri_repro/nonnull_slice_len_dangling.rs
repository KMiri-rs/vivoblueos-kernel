// `support::nonnull_slice_len` is a safe `pub fn` with no documented
// pointer precondition (support.rs:223-228). Its body forms
// `&*(ptr.as_ptr() as *const [MaybeUninit<T>])`, i.e. a real shared reference
// to a `[MaybeUninit<T>]`, before `.len()` reads the fat pointer. For a
// length-1 dangling `NonNull<u8>` the place is non-zero-sized and not part of
// any allocation, so that reference is dangling.
extern crate alloc;
use blueos_test_macro::test;
use core::ptr::NonNull;

use crate::support::{nonnull_slice_from_raw_parts, nonnull_slice_len};

// Exactly the trigger of the claim: safe NonNull::dangling() + safe
// nonnull_slice_from_raw_parts(len = 1) + safe nonnull_slice_len.
#[test]
fn poc1_dangling_nonnull_slice_len() {
    let p = NonNull::<u8>::dangling();
    semihosting::println!("REPRO evidence ptr={:#x}", p.as_ptr() as usize);
    let fat = nonnull_slice_from_raw_parts(p, 1);
    semihosting::println!("REPRO evidence fat_len=1");
    semihosting::println!("REPRO trigger");
    let n = nonnull_slice_len(fat);
    semihosting::println!("REPRO after len={}", n);
}

// Same shape with a zero-length slice: a zero-sized place is not dangling, so
// this run must stay clean. It shows the PoC is not reporting the call itself.
#[test]
fn control1_zero_len_dangling_slice() {
    let p = NonNull::<u8>::dangling();
    let fat = nonnull_slice_from_raw_parts(p, 0);
    semihosting::println!("REPRO evidence fat_len=0");
    semihosting::println!("REPRO control ok");
    let n = nonnull_slice_len(fat);
    semihosting::println!("REPRO after len={}", n);
}

// Same call on a real allocation: reads the length back, no UB.
#[test]
fn control2_live_allocation_slice_len() {
    let mut v = alloc::vec![7u8; 8];
    let p = NonNull::new(v.as_mut_ptr()).unwrap();
    let fat = nonnull_slice_from_raw_parts(p, 8);
    semihosting::println!("REPRO evidence fat_len=8");
    semihosting::println!("REPRO control ok");
    let n = nonnull_slice_len(fat);
    semihosting::println!("REPRO after len={}", n);
}
