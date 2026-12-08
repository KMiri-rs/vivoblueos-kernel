// reviewer re-run, 12-09): the grader ran the board's default heap
// (slab_dynamic, whose reallocate_unknown_align is checked) and refuted. The
// claim is about TLSF, the default for most native boards (esp32c6, pico2,
// gd32*): Tlsf::reallocate_unknown_align (allocator/src/tlsf.rs:1046) builds
// Layout::from_size_align_unchecked(new_size, 8) with no bound on new_size.
// Kernel path on a TLSF board: safe allocator::realloc(p, n) ->
// HEAP.realloc_unknown_align -> Tlsf::reallocate_unknown_align.
use alloc::alloc::Layout;
use allocator_crate::tlsf::TlsfHeap;
use blueos_test_macro::test;
use core::mem::MaybeUninit;

#[repr(C, align(4096))]
struct Arena([MaybeUninit<u8>; 1 << 16]);
static mut ARENA: Arena = Arena([MaybeUninit::uninit(); 1 << 16]);
static mut HEAP: TlsfHeap = TlsfHeap::new();

fn heap() -> &'static mut TlsfHeap {
    // SAFETY: single test thread; HEAP is used by this test only.
    unsafe {
        let h = &mut *core::ptr::addr_of_mut!(HEAP);
        let a = &mut *core::ptr::addr_of_mut!(ARENA);
        h.insert_free_block(&mut a.0[..]);
        h
    }
}

#[test]
fn poc1_tlsf_realloc_to_usize_max() {
    let h = heap();
    let p = h.allocate(&Layout::from_size_align(16, 8).unwrap()).unwrap();
    semihosting::println!("REPRO trigger reallocate_unknown_align(p, usize::MAX)");
    // SAFETY: p is a live block from this heap (the only documented obligation).
    let r = unsafe { h.reallocate_unknown_align(p, usize::MAX) };
    semihosting::println!("REPRO after -> {}", r.is_some());
}

#[test]
fn control1_tlsf_realloc_small() {
    let h = heap();
    let p = h.allocate(&Layout::from_size_align(16, 8).unwrap()).unwrap();
    // SAFETY: as above.
    let r = unsafe { h.reallocate_unknown_align(p, 64) };
    semihosting::println!("REPRO control ok -> {}", r.is_some());
}
