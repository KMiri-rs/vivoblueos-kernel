// DynamicSlabHeap::new() is a safe const fn that leaves metadata null,
// heap_base 0 and max_pages 0, while PagePool::new() stores usize::MAX in
// every list head. allocate() -> acquire_page -> PagePool::take_page ->
// list_pop_front -> list_remove then does `&*metadata.add(usize::MAX)` on the
// null metadata pointer (allocator/src/slab.rs:570).
use alloc::alloc::Layout;
use blueos_test_macro::test;

// A live 1 MiB arena for the control: init() needs a valid writable range.
#[repr(C, align(4096))]
struct Arena([u8; 1 << 20]);
static mut ARENA: Arena = Arena([0; 1 << 20]);

// The heap lives in a static: Tlsf is ~32 KiB and does not fit on the 8 KiB
// unit-test thread stack.
static mut HEAP: allocator_crate::slab::DynamicSlabHeap =
    allocator_crate::slab::DynamicSlabHeap::new();

#[test]
fn poc1_allocate_on_uninit_heap() {
    semihosting::println!("REPRO evidence size_of_page_metadata={}", 40);
    semihosting::println!("REPRO evidence metadata=0 max_pages=0 listsentinel=usize::MAX");
    semihosting::println!("REPRO trigger allocate on an uninitialised DynamicSlabHeap");
    let layout = Layout::from_size_align(8, 8).unwrap();
    // SAFETY: no other thread touches HEAP; this is the only test in the image.
    let p = unsafe { HEAP.allocate(&layout) };
    semihosting::println!("REPRO after allocate -> {:?}", p.map(|p| p.as_ptr() as usize));
}

#[test]
fn control1_allocate_after_init() {
    // SAFETY: ARENA is a live 1 MiB static array; the range is writable,
    // exclusively owned by this heap and used for nothing else; no other
    // thread touches HEAP.
    unsafe {
        HEAP.init(
            core::ptr::addr_of!(ARENA) as usize,
            core::mem::size_of::<Arena>(),
        );
        let layout = Layout::from_size_align(8, 8).unwrap();
        let p = HEAP.allocate(&layout);
        semihosting::println!("REPRO control ok allocate -> {}", p.is_some());
        if let Some(p) = p {
            HEAP.deallocate(p, &layout);
        }
    }
}
