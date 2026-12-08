// SlabHeap::reallocate_unknown_align builds a Layout for the new size
// with Layout::from_size_align_unchecked(new_size, size_of::<usize>())
// (allocator/src/slab.rs:359). A new_size of usize::MAX violates the
// constructor's precondition (size rounded up to align must fit in isize).
// SlabHeap is compiled unconditionally in the allocator crate, so it is
// reachable from a kernel unit test even though the board's heap is the
// dynamic slab.
use alloc::alloc::Layout;
use blueos_test_macro::test;

type TestSlabHeap = allocator_crate::slab::SlabHeap<1, 1, 1, 1, 1, 1, 1, 1, 1, 1>;

#[repr(C, align(4096))]
struct Arena([u8; 1 << 20]);
static mut ARENA: Arena = Arena([0; 1 << 20]);

// The heap lives in a static: SlabHeap embeds a ~32 KiB Tlsf, which does not
// fit on the 8 KiB unit-test thread stack.
static mut HEAP: TestSlabHeap = TestSlabHeap::new();

#[test]
fn poc1_realloc_to_usize_max() {
    // SAFETY: ARENA is a live 1 MiB static array; the range is writable,
    // exclusively owned by this heap and used for nothing else; no other
    // thread touches HEAP.
    unsafe {
        HEAP.init(
            core::ptr::addr_of!(ARENA) as usize,
            core::mem::size_of::<Arena>(),
        );
    }
    let layout = Layout::from_size_align(16, 8).unwrap();
    // SAFETY: no other thread touches HEAP; this is the only test.
    let p = unsafe { HEAP.allocate(&layout) }.unwrap();
    semihosting::println!("REPRO evidence slab_block={:#x}", p.as_ptr() as usize);
    semihosting::println!("REPRO trigger reallocate_unknown_align(ptr, usize::MAX)");
    // SAFETY: p was returned by this heap's allocate() and is still live. The
    // function documents no constraint on new_size, and usize::MAX is a value
    // a C realloc caller may pass (failure must be a null return).
    let r = unsafe { HEAP.reallocate_unknown_align(p, usize::MAX) };
    semihosting::println!("REPRO after -> {}", r.is_some());
}

#[test]
fn control1_realloc_same_block_size() {
    // SAFETY: ARENA is a live 1 MiB static array; the range is writable,
    // exclusively owned by this heap and used for nothing else; no other
    // thread touches HEAP.
    unsafe {
        HEAP.init(
            core::ptr::addr_of!(ARENA) as usize,
            core::mem::size_of::<Arena>(),
        );
    }
    let layout = Layout::from_size_align(16, 8).unwrap();
    // SAFETY: no other thread touches HEAP; this is the only test.
    let p = unsafe { HEAP.allocate(&layout) }.unwrap();
    // SAFETY: p is a live block from this heap; new_size 16 fits the block.
    let r = unsafe { HEAP.reallocate_unknown_align(p, 16) };
    semihosting::println!(
        "REPRO control ok same_ptr={}",
        r.map(|q| q.as_ptr() == p.as_ptr()).unwrap_or(false)
    );
}
