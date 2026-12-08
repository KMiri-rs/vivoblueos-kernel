// AtomicListReverseIterator::new (typed_atomic_ilist.rs:234-239) does not
// treat a null prev as the end of the chain, so next() dereferences it
// (line 250). With head = None on an initialized sentinel list it yields the
// list's own head sentinel, and owner() on that sentinel subtracts the adapter
// offset from an address that is not inside a T (lines 61-64).
extern crate alloc;
use alloc::boxed::Box;
use blueos_infra::list::typed_atomic_ilist::{AtomicListHead, AtomicListReverseIterator};
use blueos_test_macro::test;
use core::ptr::NonNull;

#[repr(C)]
pub struct ReproFoo {
    pub head: [u8; 8],
    pub lh: AtomicListHead<ReproFoo, ReproAdapter>,
    pub tail: [u8; 8],
    pub id: usize,
}

blueos_infra::impl_simple_intrusive_adapter!(ReproAdapter, ReproFoo, lh);

// poc1: a fresh tail has prev == null, and the bound is non-null, so the
// equality check misses and line 250 reads (*null).prev_ptr().
#[test]
fn poc1_reverse_iterator_null_prev() {
    let tail = AtomicListHead::<ReproFoo, ReproAdapter>::new();
    let head = AtomicListHead::<ReproFoo, ReproAdapter>::new();
    semihosting::println!("REPRO evidence tail_prev_null={}", tail.prev().is_none());
    semihosting::println!("REPRO trigger");
    let mut it = AtomicListReverseIterator::new(&tail, Some(NonNull::from(&head)));
    let x = it.next();
    semihosting::println!("REPRO after next={}", x.is_some());
}

// poc2: head = None yields the head sentinel; owner() then does ptr.sub(8)
// from a Box that holds only the 16-byte sentinel.
#[test]
fn poc2_sentinel_owner_oob() {
    let mut head = Box::new(AtomicListHead::<ReproFoo, ReproAdapter>::new());
    let mut tail = Box::new(AtomicListHead::<ReproFoo, ReproAdapter>::new());
    assert!(AtomicListHead::insert_after(&mut head, &mut tail));
    semihosting::println!("REPRO evidence head_addr={:#x}", &*head as *const _ as usize);
    semihosting::println!("REPRO evidence offset={}", core::mem::offset_of!(ReproFoo, lh));
    semihosting::println!("REPRO trigger");
    let mut it = AtomicListReverseIterator::new(&tail, None);
    let node = it.next().unwrap();
    // SAFETY: node is the list's live head sentinel, valid for reads.
    let r = unsafe { node.as_ref() }.owner();
    let _ = r.head[0];
    semihosting::println!("REPRO after");
}

// Control: the same iterator with the head bound, on an initialized list.
#[test]
fn control1_reverse_iterator_bounded() {
    let mut head = AtomicListHead::<ReproFoo, ReproAdapter>::new();
    let mut tail = AtomicListHead::<ReproFoo, ReproAdapter>::new();
    assert!(AtomicListHead::insert_after(&mut head, &mut tail));
    let mut it = AtomicListReverseIterator::new(&tail, Some(NonNull::from(&head)));
    semihosting::println!("REPRO control ok next={}", it.next().is_some());
    semihosting::println!("REPRO after");
}
