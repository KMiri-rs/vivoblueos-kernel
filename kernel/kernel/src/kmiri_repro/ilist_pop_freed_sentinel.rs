// IouListHeadMut (typed_ilist.rs:24-30) carries only PhantomData<&'a mut T>
// and no lifetime of the List, so List::pop (typed_ilist.rs:417-432) can run
// after the List allocation is gone and detach writes the freed sentinels.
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
fn poc1_pop_after_list_dropped() {
    let mut l = Box::new(List::<ReproFoo, ReproAdapter>::new());
    assert!(l.init());
    let mut val = ReproFoo { node: ListHead::new(), id: 42 };
    semihosting::println!(
        "REPRO evidence node_addr={:#x}",
        &val.node as *const _ as usize
    );
    semihosting::println!("REPRO evidence list_addr={:#x}", &*l as *const _ as usize);
    let borrow = l.push(&mut val).unwrap();
    semihosting::println!("REPRO evidence is_empty_after_push={}", l.is_empty());
    semihosting::println!("REPRO trigger");
    drop(l);
    semihosting::println!("REPRO evidence list_freed=1");
    let mut l2 = Box::new(List::<ReproFoo, ReproAdapter>::new());
    assert!(l2.init());
    let r = l2.pop(borrow);
    semihosting::println!("REPRO after pop={}", r.is_some());
}

// Control: pop while the list that owns the node is still alive.
#[test]
fn control1_pop_before_list_dropped() {
    let mut l = Box::new(List::<ReproFoo, ReproAdapter>::new());
    assert!(l.init());
    let mut val = ReproFoo { node: ListHead::new(), id: 42 };
    let borrow = l.push(&mut val).unwrap();
    semihosting::println!("REPRO control ok");
    let r = l.pop(borrow);
    semihosting::println!("REPRO after pop={}", r.is_some());
}
