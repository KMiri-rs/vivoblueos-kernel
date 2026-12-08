// HoleList::extend rounds the extension to align_of::<Hole>() = 8
// (llff_hole.rs:516), so a contract-valid extend(40) moves `top` from 0 mod 16
// to 8 mod 16. The next allocation from a hole created at that `top` does
// `hole_addr_u8.cast::<UsedBlockHdr>().as_mut()` (llff_hole.rs:202-203), and
// UsedBlockHdr is repr(align(16)) on 64-bit (block.rs:36-39), so the reference
// is misaligned.
use alloc::alloc::Layout;
use blueos_test_macro::test;

#[repr(C, align(32))]
struct Arena([u8; 4096]);
static mut ARENA: Arena = Arena([0; 4096]);

#[test]
fn poc1_extend_then_allocate() {
    let base = core::ptr::addr_of!(ARENA) as usize;
    semihosting::println!("REPRO evidence base_mod_32={}", base % 32);
    // SAFETY: base..base+128 lies inside the live static ARENA, is writable
    // and is used for nothing else.
    let mut heap = unsafe { allocator_crate::llff::Heap::new(base as *mut u8, 128) };
    // SAFETY: the 40 bytes after base+128 exist in ARENA and have the same
    // 'static lifetime as the original range, which is all extend() requires.
    unsafe { heap.extend(40) };
    let l1 = Layout::from_size_align(120, 1).unwrap();
    let p1 = heap.allocate_first_fit(&l1).unwrap();
    semihosting::println!("REPRO evidence p1={:#x}", p1.as_ptr() as usize);
    // SAFETY: the 64 bytes after the current top exist in ARENA, same lifetime.
    unsafe { heap.extend(64) };
    let l2 = Layout::from_size_align(1, 1).unwrap();
    semihosting::println!("REPRO trigger allocate from the 8-mod-16 hole");
    let p2 = heap.allocate_first_fit(&l2);
    semihosting::println!("REPRO after p2={:?}", p2.map(|p| p.as_ptr() as usize));
}

#[test]
fn control1_extend_aligned_top() {
    let base = core::ptr::addr_of!(ARENA) as usize;
    // SAFETY: base..base+128 lies inside the live static ARENA, exclusively owned.
    let mut heap = unsafe { allocator_crate::llff::Heap::new(base as *mut u8, 128) };
    // SAFETY: the 64 bytes after base+128 exist in ARENA with the same lifetime.
    unsafe { heap.extend(64) };
    let l1 = Layout::from_size_align(120, 1).unwrap();
    let p1 = heap.allocate_first_fit(&l1).unwrap();
    // SAFETY: the 64 bytes after the current top exist in ARENA with the same lifetime.
    unsafe { heap.extend(64) };
    let l2 = Layout::from_size_align(1, 1).unwrap();
    let p2 = heap.allocate_first_fit(&l2);
    semihosting::println!(
        "REPRO control ok p1={:#x} p2={:?}",
        p1.as_ptr() as usize,
        p2.map(|p| p.as_ptr() as usize)
    );
}
