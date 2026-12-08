// scandir with no match leaves *namelist = NonNull::dangling() (0x8); this is what free(namelist) does on a TLSF board:
// allocator::free(8) (allocator/mod.rs:276-287) -> TlsfHeap::deallocate_unknown_align
// (allocator/tlsf/heap.rs:63-69, the debug checks are cfg(debugging_allocator) only)
// -> Tlsf::deallocate_unknown_align(NonNull(8)) (allocator/src/tlsf.rs:894).
use alloc::alloc::Layout;
use allocator_crate::tlsf::TlsfHeap;
use blueos_test_macro::test;
use core::mem::MaybeUninit;
use core::ptr::NonNull;
#[repr(C, align(4096))]
struct Arena([MaybeUninit<u8>; 1 << 16]);
static mut ARENA: Arena = Arena([MaybeUninit::uninit(); 1 << 16]);
static mut HEAP: TlsfHeap = TlsfHeap::new();
fn heap() -> &'static mut TlsfHeap { unsafe { let h = &mut *core::ptr::addr_of_mut!(HEAP); let a = &mut *core::ptr::addr_of_mut!(ARENA); h.insert_free_block(&mut a.0[..]); h } }
#[test] fn poc1_tlsf_free_dangling_8() { let h = heap(); let _p = h.allocate(&Layout::from_size_align(16, 8).unwrap()).unwrap(); let d: NonNull<u8> = NonNull::<*mut u8>::dangling().cast(); semihosting::println!("REPRO trigger deallocate_unknown_align({:p})", d.as_ptr()); let n = unsafe { h.deallocate_unknown_align(d) }; semihosting::println!("REPRO after n={}", n); }
#[test] fn control1_tlsf_free_real() { let h = heap(); let p = h.allocate(&Layout::from_size_align(16, 8).unwrap()).unwrap(); let n = unsafe { h.deallocate_unknown_align(p) }; semihosting::println!("REPRO control ok n={}", n); }
