// Heap::from_slice / init_from_slice are safe pub fns that hand the
// slice to HoleList::new, which only debug_asserts the arena size
// (llff_hole.rs:326 and :332) and then writes a 16-byte Hole at
// align_up(addr, GRANULARITY) (llff_hole.rs:336).
//
// This build has -Cdebug-assertions, so the debug_assert! is a real guard:
// the short slice panics there before the store. The PoC shows the guard
// fires on the claimed path.
use blueos_test_macro::test;

// 5 bytes: below the documented 16..24-byte minimum, so from_slice is
// documented to panic; it must not write out of bounds.
static mut SHORT: [core::mem::MaybeUninit<u8>; 5] = [core::mem::MaybeUninit::uninit(); 5];

#[repr(C, align(32))]
struct Big([core::mem::MaybeUninit<u8>; 4096]);
static mut BIG: Big = Big([core::mem::MaybeUninit::uninit(); 4096]);

#[test]
fn poc1_from_slice_short() {
    semihosting::println!("REPRO evidence slice_len=5 granularity={}", 32);
    semihosting::println!("REPRO trigger Heap::from_slice on a 5-byte slice");
    // SAFETY: SHORT is a static array, so the mutable reference is valid for
    // 'static; from_slice is the safe entry point under test.
    let heap = allocator_crate::llff::Heap::from_slice(unsafe { &mut SHORT });
    semihosting::println!("REPRO after from_slice -> {}", heap.bottom() as usize);
}

#[test]
fn control1_from_slice_big() {
    // SAFETY: BIG is a static array, so the mutable reference is valid for
    // 'static; it is 32-byte aligned and 4096 bytes long.
    let mut heap = allocator_crate::llff::Heap::from_slice(unsafe { &mut BIG.0 });
    let layout = alloc::alloc::Layout::from_size_align(64, 1).unwrap();
    let p = heap.allocate_first_fit(&layout);
    semihosting::println!("REPRO control ok allocate -> {}", p.is_some());
    if let Some(p) = p {
        // SAFETY: p was returned by allocate_first_fit with `layout`.
        unsafe { heap.deallocate(p, &layout) };
    }
}
