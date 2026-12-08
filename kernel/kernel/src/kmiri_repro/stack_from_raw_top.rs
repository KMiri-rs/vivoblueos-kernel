// `Stack::from_raw(base, size)` is a safe `pub fn` (thread/mod.rs:177)
// that only rejects null, a size below `align_of::<Context>()` and a
// misaligned base. It stores the raw pointer. `Stack::top`
// (thread/mod.rs:143-144) then does `self.storage.base().add(self.size())`,
// a non-zero `pointer::add`, which requires the pointer to be derived from an
// allocated object and the whole range to be inside it.
use blueos_test_macro::test;
use crate::thread::Stack;

// The claim's exact trigger: a pointer cast from an integer, so there is no
// allocated object at all.
#[test]
fn poc1_from_raw_integer_pointer_top() {
    let stk = Stack::from_raw(16 as *mut u8, 64).unwrap();
    semihosting::println!(
        "REPRO evidence base={:#x} size={}",
        stk.base() as usize,
        stk.size()
    );
    semihosting::println!("REPRO trigger");
    let top = stk.top();
    semihosting::println!("REPRO after top={:#x}", top as usize);
}

// Same `add` with a pointer that does have provenance: a real 64-byte
// allocation, but `from_raw` is told the size is 4096, so `top()` offsets
// 4 KiB past the end of a 64-byte allocation.
#[repr(align(16))]
struct Align16([u8; 64]);

#[test]
fn poc2_from_raw_size_past_allocation_top() {
    let mut buf = Align16([0u8; 64]);
    let base = buf.0.as_mut_ptr();
    let stk = Stack::from_raw(base, 4096).unwrap();
    semihosting::println!(
        "REPRO evidence base={:#x} declared=4096 real=64",
        base as usize
    );
    semihosting::println!("REPRO trigger");
    let top = stk.top();
    semihosting::println!("REPRO after top={:#x}", top as usize);
}

// Control: the same real allocation and the exact size, so `top()` is one
// byte past the end (allowed by `pointer::add`).
#[test]
fn control1_from_raw_exact_size_top() {
    let mut buf = Align16([0u8; 64]);
    let base = buf.0.as_mut_ptr();
    let stk = Stack::from_raw(base, 64).unwrap();
    let top = stk.top();
    semihosting::println!(
        "REPRO control ok one_past_end={}",
        top as usize == base as usize + 64
    );
}
