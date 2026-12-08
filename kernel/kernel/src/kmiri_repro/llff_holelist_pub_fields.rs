// `HoleList` (allocator/src/llff_hole.rs:35) exposes `first`, `bottom`,
// `top` and `pending_extend` as public fields, and `Hole` (llff_hole.rs:49)
// exposes `size` and `next`. `HoleList::empty()` is a safe `pub const fn`.
// Safe code can therefore install a 16-byte `Hole` as `first.next`;
// `allocate_first_fit` then trusts it and `split_current` writes the
// back-padding `Hole` at `hole + new_size` (llff_hole.rs:186-192), outside the
// 16-byte object.
extern crate alloc;

use allocator_crate::llff_hole::{Hole, HoleList};
use blueos_test_macro::test;
use core::alloc::Layout;

// `UsedBlockHdr` needs 16-byte alignment. Wrapping the fabricated hole in a
// 16-byte-aligned value lets the run get past the header reference at
// llff_hole.rs:203 and reach the claimed back-padding write.
#[repr(align(16))]
struct AlignedHole(Hole);

// Trigger: the public `first.next` field of a safe `HoleList::empty()` gets a
// pointer to a 16-byte heap `Hole` that claims to be 4096 bytes. The
// back-padding write then lands 544 bytes past the start of the 16-byte
// allocation.
#[test]
fn poc1_stack_hole_out_of_bounds_write() {
    let mut list = HoleList::empty();
    // The object is 16 bytes; it claims to be a 4096-byte hole.
    let mut aligned: alloc::boxed::Box<AlignedHole> =
        alloc::boxed::Box::new(AlignedHole(Hole { size: 4096, next: None }));
    semihosting::println!(
        "REPRO evidence hole_obj_size={}",
        core::mem::size_of::<Hole>()
    );
    semihosting::println!("REPRO trigger");
    list.first.next = Some(core::ptr::NonNull::from(&mut aligned.0));
    semihosting::println!(
        "REPRO evidence installed_next_is_some={}",
        list.first.next.is_some()
    );
    // new_size = 16 (header) + 512 = 544, so the back-padding Hole is written
    // at hole + 544, far outside the 16-byte allocation.
    let layout = Layout::from_size_align(512, 8).unwrap();
    let r = list.allocate_first_fit(&layout);
    semihosting::println!("REPRO evidence alloc_ok={}", r.is_ok());
    semihosting::println!("REPRO after");
}

// The 8-byte-aligned stack `Hole` stops earlier: `block.as_mut()` at
// llff_hole.rs:203 constructs a `&mut UsedBlockHdr` (align 16) at an 8-aligned
// address, which is already a misaligned reference.
#[test]
fn poc2_stack_hole_misaligned_header() {
    let mut list = HoleList::empty();
    let mut hole = Hole { size: 64, next: None };
    semihosting::println!("REPRO trigger");
    list.first.next = Some(core::ptr::NonNull::from(&mut hole));
    let layout = Layout::from_size_align(8, 8).unwrap();
    let r = list.allocate_first_fit(&layout);
    semihosting::println!("REPRO evidence alloc_ok={}", r.is_ok());
    semihosting::println!("REPRO after");
}

// Control: the same fabricated list, but no allocation, so `split_current`'s
// write through the public field never runs.
#[test]
fn control1_stack_hole_without_allocation() {
    let mut list = HoleList::empty();
    let mut aligned = AlignedHole(Hole { size: 64, next: None });
    list.first.next = Some(core::ptr::NonNull::from(&mut aligned.0));
    semihosting::println!("REPRO control ok");
    semihosting::println!(
        "REPRO evidence has_cursor={}",
        list.cursor().is_some()
    );
    semihosting::println!("REPRO after");
}
