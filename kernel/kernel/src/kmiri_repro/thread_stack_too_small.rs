// a stack smaller than arch::Context + align is accepted and
// Thread::init writes the saved Context below the stack allocation.
extern crate alloc;
use blueos_test_macro::test;
use core::mem::size_of;

use crate::thread::{self, Entry, Stack};

#[repr(align(16))]
struct ReproBuf([u8; 16]);

static mut REPRO_BUF: ReproBuf = ReproBuf([0; 16]);

#[test]
fn poc1_stack_below_context() {
    let size = 16usize;
    let stack = Stack::from_size(size).unwrap();
    semihosting::println!("REPRO evidence stack_base={:#x}", stack.base() as usize);
    semihosting::println!("REPRO evidence stack_size={}", stack.size());
    semihosting::println!(
        "REPRO evidence context_plus_align={}",
        size_of::<crate::arch::Context>() + core::mem::align_of::<crate::arch::Context>()
    );
    semihosting::println!("REPRO trigger");
    let t = thread::Builder::new(Entry::Closure(alloc::boxed::Box::new(|| {})))
        .set_stack(stack)
        .build();
    semihosting::println!("REPRO after");
    drop(t);
}

// Control: a stack that fits the saved Context, same construction path.
#[test]
fn control1_stack_large_enough() {
    let size = 4096usize;
    let stack = Stack::from_size(size).unwrap();
    semihosting::println!("REPRO evidence stack_base={:#x}", stack.base() as usize);
    semihosting::println!("REPRO evidence stack_size={}", stack.size());
    semihosting::println!("REPRO control ok");
    let t = thread::Builder::new(Entry::Closure(alloc::boxed::Box::new(|| {})))
        .set_stack(stack)
        .build();
    semihosting::println!("REPRO after");
    drop(t);
}

// The same underflow through Stack::from_raw with a 16-byte static buffer:
// the context is written 256 bytes before the static.
#[test]
fn poc2_from_raw_static_buffer() {
    let base = core::ptr::addr_of_mut!(REPRO_BUF).cast::<u8>();
    let stack = Stack::from_raw(base, 16).unwrap();
    semihosting::println!("REPRO evidence stack_base={:#x}", base as usize);
    semihosting::println!("REPRO evidence stack_size=16");
    semihosting::println!("REPRO trigger");
    let t = thread::Builder::new(Entry::Closure(alloc::boxed::Box::new(|| {})))
        .set_stack(stack)
        .build();
    semihosting::println!("REPRO after");
    drop(t);
}

// The same underflow through Stack::from_raw with a 16-byte stack local.
#[test]
fn poc3_from_raw_stack_buffer() {
    let mut buf = ReproBuf([0; 16]);
    let base = buf.0.as_mut_ptr();
    let stack = Stack::from_raw(base, 16).unwrap();
    semihosting::println!("REPRO evidence stack_base={:#x}", base as usize);
    semihosting::println!("REPRO evidence stack_size=16");
    semihosting::println!("REPRO trigger");
    let t = thread::Builder::new(Entry::Closure(alloc::boxed::Box::new(|| {})))
        .set_stack(stack)
        .build();
    semihosting::println!("REPRO after");
    drop(t);
}
