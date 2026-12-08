// List::push (typed_ilist.rs:406-415) links val.node and returns a token
// whose lifetime ends with val; dropping the token does not unlink, so val can
// be freed while the list still points at it (front, typed_ilist.rs:434-441).
extern crate alloc;
use alloc::boxed::Box;
use blueos_infra::list::typed_ilist::{List, ListHead};
use blueos_test_macro::test;

pub struct ReproFoo {
    pub node: ListHead<ReproFoo, ReproAdapter>,
    pub id: usize,
}

blueos_infra::impl_simple_intrusive_adapter!(ReproAdapter, ReproFoo, node);

#[test]
fn poc1_front_after_value_dropped() {
    let mut l = List::<ReproFoo, ReproAdapter>::new();
    assert!(l.init());
    {
        let mut val = Box::new(ReproFoo { node: ListHead::new(), id: 7 });
        let tok = l.push(&mut val).unwrap();
        semihosting::println!("REPRO evidence pushed=1");
        drop(tok);
    }
    semihosting::println!("REPRO evidence is_empty_after_drop={}", l.is_empty());
    semihosting::println!("REPRO trigger");
    let r = l.front();
    semihosting::println!("REPRO after front={}", r.is_some());
    let r = r.unwrap();
    let _ = r.id;
}

// Control: keep val alive, so the node the list points at is still live.
#[test]
fn control1_front_value_alive() {
    let mut l = List::<ReproFoo, ReproAdapter>::new();
    assert!(l.init());
    let mut val = Box::new(ReproFoo { node: ListHead::new(), id: 7 });
    {
        let tok = l.push(&mut val).unwrap();
        drop(tok);
    }
    semihosting::println!("REPRO control ok");
    let r = l.front();
    semihosting::println!("REPRO after front={}", r.is_some());
    let _ = r.unwrap().id;
}
