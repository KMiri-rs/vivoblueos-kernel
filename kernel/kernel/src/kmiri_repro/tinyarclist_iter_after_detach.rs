// TinyArcList::iter (tinyarc/mod.rs:394, Item = &'a T at mod.rs:525)
// returns node.as_ref().owner() (mod.rs:529), a &T whose lifetime is the list
// borrow, not the forgotten strong count. front() (mod.rs:347) clones a handle,
// detach() (mod.rs:370) decrements it, and dropping the last handle frees the
// TinyArcInner block (mod.rs:225). The iterator reference is then dangling.
extern crate alloc;
use blueos_infra::{
    impl_simple_intrusive_adapter,
    list::typed_atomic_ilist::AtomicListHead,
    tinyarc::{TinyArc, TinyArcList},
};
use blueos_test_macro::test;

struct Node {
    id: usize,
    link: AtomicListHead<Node, NodeAd>,
}

impl_simple_intrusive_adapter!(NodeAd, Node, link);

fn node(id: usize) -> TinyArc<Node> {
    TinyArc::new(Node {
        id,
        link: AtomicListHead::new(),
    })
}

// Initialise the list in place: returning it by value would move `head` and
// `tail` and leave the node's `prev`/`next` pointing at the dead frame, which
// is the separate #612 move-after-init bug, not this claim.
fn build(list: &mut TinyArcList<Node, NodeAd>) {
    assert!(list.init());
    assert!(list.push_back(node(7)));
}

#[test]
fn poc1_iter_ref_outlives_last_handle() {
    let mut list = TinyArcList::<Node, NodeAd>::new();
    build(&mut list);
    let r = list.iter().next().unwrap();
    semihosting::println!("REPRO evidence iter_ref_id={}", r.id);
    let mut owned = list.front().unwrap();
    semihosting::println!(
        "REPRO evidence rc_with_front_handle={}",
        TinyArc::strong_count(&owned)
    );
    let ok = TinyArcList::<Node, NodeAd>::detach(&mut owned);
    semihosting::println!(
        "REPRO evidence detached={} rc_after_detach={}",
        ok,
        TinyArc::strong_count(&owned)
    );
    semihosting::println!("REPRO trigger");
    drop(owned);
    semihosting::println!("REPRO after last_handle_dropped");
    let v = r.id;
    semihosting::println!("REPRO after read id={}", v);
}

// Control: the same sequence, but the reference is read before the last
// handle is dropped, so the trigger (free before read) is removed.
#[test]
fn control1_read_before_last_drop() {
    let mut list = TinyArcList::<Node, NodeAd>::new();
    build(&mut list);
    let r = list.iter().next().unwrap();
    semihosting::println!("REPRO evidence iter_ref_id={}", r.id);
    let mut owned = list.front().unwrap();
    semihosting::println!(
        "REPRO evidence rc_with_front_handle={}",
        TinyArc::strong_count(&owned)
    );
    let ok = TinyArcList::<Node, NodeAd>::detach(&mut owned);
    semihosting::println!(
        "REPRO evidence detached={} rc_after_detach={}",
        ok,
        TinyArc::strong_count(&owned)
    );
    let before = r.id;
    semihosting::println!("REPRO control ok id_before_drop={}", before);
    drop(owned);
    semihosting::println!("REPRO control after drop");
}
