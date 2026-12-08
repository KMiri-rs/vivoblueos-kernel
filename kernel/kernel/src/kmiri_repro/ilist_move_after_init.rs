// List::init (typed_ilist.rs:320-322) stores absolute addresses of the
// list's own head and tail in the sentinels; List is a plain movable struct,
// so after a move head.next still points at the old tail and front()
// (typed_ilist.rs:434-441) walks into the dead storage.
extern crate alloc;
use alloc::boxed::Box;
use blueos_infra::list::typed_ilist::{List, ListHead};
use blueos_test_macro::test;

pub struct ReproFoo {
    pub node: ListHead<ReproFoo, ReproAdapter>,
    pub id: usize,
}

blueos_infra::impl_simple_intrusive_adapter!(ReproAdapter, ReproFoo, node);

fn make_list() -> Box<List<ReproFoo, ReproAdapter>> {
    let mut l = Box::new(List::<ReproFoo, ReproAdapter>::new());
    assert!(l.init());
    l
}

// Moving the List out of the Box frees the allocation that holds the
// sentinels, while the copy's head.next keeps the old tail address.
#[test]
fn poc1_front_after_move() {
    let l = *make_list();
    semihosting::println!("REPRO evidence is_empty_after_move={}", l.is_empty());
    semihosting::println!("REPRO trigger");
    let r = l.front();
    semihosting::println!("REPRO after front={}", r.is_some());
    let r = r.unwrap();
    let _ = r.id;
}

// Control: the same List, not moved.
#[test]
fn control1_front_without_move() {
    let mut l = List::<ReproFoo, ReproAdapter>::new();
    assert!(l.init());
    semihosting::println!("REPRO evidence is_empty_after_move={}", l.is_empty());
    let r = l.front();
    semihosting::println!("REPRO control ok front={}", r.is_some());
    semihosting::println!("REPRO after");
}
