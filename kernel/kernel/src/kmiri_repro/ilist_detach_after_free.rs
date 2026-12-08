// ListHead::prev and next are public Option<NonNull<_>> fields
// (typed_ilist.rs:33-38), and the safe detach (typed_ilist.rs:217-231) forms a
// &mut ListHead from them and writes through it.
extern crate alloc;
use alloc::boxed::Box;
use blueos_infra::list::typed_ilist::ListHead;
use blueos_test_macro::test;
use core::ptr::NonNull;

pub struct ReproFoo {
    pub lh: ListHead<ReproFoo, ReproAdapter>,
    pub id: usize,
}

blueos_infra::impl_simple_intrusive_adapter!(ReproAdapter, ReproFoo, lh);

// poc1: the neighbour head is freed after being linked; detach still writes
// through b.prev (typed_ilist.rs:222-224).
#[test]
fn poc1_detach_dropped_neighbor() {
    let mut b = ListHead::<ReproFoo, ReproAdapter>::new();
    let mut a = Box::new(ListHead::<ReproFoo, ReproAdapter>::new());
    assert!(ListHead::insert_after(&mut a, &mut b));
    semihosting::println!(
        "REPRO evidence b_prev={:#x}",
        b.prev.map(|p| p.as_ptr() as usize).unwrap_or(0)
    );
    semihosting::println!("REPRO evidence head_addr={:#x}", &*a as *const _ as usize);
    semihosting::println!("REPRO trigger");
    drop(a);
    semihosting::println!("REPRO evidence head_freed=1");
    let ok = ListHead::detach(&mut b);
    semihosting::println!("REPRO after detach={}", ok);
}

// poc2: a dangling pointer planted through the public field; detach
// dereferences it at typed_ilist.rs:225-227.
#[test]
fn poc2_detach_dangling_next() {
    let mut h = ListHead::<ReproFoo, ReproAdapter>::new();
    h.next = Some(NonNull::dangling());
    semihosting::println!("REPRO evidence planted_dangling=1");
    semihosting::println!("REPRO trigger");
    let ok = ListHead::detach(&mut h);
    semihosting::println!("REPRO after detach={}", ok);
}

// Control: a detached head, so detach returns false without touching a link.
#[test]
fn control1_detach_detached_head() {
    let mut h = ListHead::<ReproFoo, ReproAdapter>::new();
    semihosting::println!("REPRO control ok");
    let ok = ListHead::detach(&mut h);
    semihosting::println!("REPRO after detach={}", ok);
}
