// TinyArcList::insert_after records a caller-supplied list head in the
// node's prev link (tinyarc/mod.rs:311 -> typed_atomic_ilist.rs:140); if that
// head is freed before detach, detach writes through the dangling prev
// (tinyarc/mod.rs:370 -> typed_atomic_ilist.rs:184).
extern crate alloc;
use alloc::boxed::Box;
use blueos_infra::list::GenericList;
use blueos_infra::tinyarc::{TinyArc, TinyArcList};
use blueos_test_macro::test;

blueos_infra::impl_simple_intrusive_adapter!(ReproAdapter, ReproNode, link);

type ReproList = TinyArcList<ReproNode, ReproAdapter>;

#[derive(Default, Debug)]
pub struct ReproNode {
    pub link: <ReproList as GenericList>::Node,
    pub id: usize,
}

fn node() -> TinyArc<ReproNode> {
    TinyArc::new(ReproNode {
        id: 1,
        ..Default::default()
    })
}

#[test]
fn poc1_detach_after_head_dropped() {
    let t = node();
    let mut head = Box::new(<ReproList as GenericList>::Node::default());
    let head_addr = &*head as *const _ as usize;
    assert!(ReproList::insert_after(&mut *head, t.clone()));
    let mut probe = t.clone();
    // SAFETY: probe is a live TinyArc to a node linked into the list.
    let link = unsafe { ReproList::list_head_of_mut_unchecked(&mut probe) };
    semihosting::println!("REPRO evidence head={:#x}", head_addr);
    semihosting::println!(
        "REPRO evidence node_prev={:#x}",
        link.prev().map(|p| p.as_ptr() as usize).unwrap_or(0)
    );
    drop(probe);
    drop(head);
    semihosting::println!("REPRO evidence head_freed=1");
    semihosting::println!("REPRO trigger");
    let mut t2 = t.clone();
    let ok = ReproList::detach(&mut t2);
    semihosting::println!("REPRO after detach={}", ok);
}

// Control: detach while the head is still alive.
#[test]
fn control1_detach_before_head_dropped() {
    let t = node();
    let mut head = Box::new(<ReproList as GenericList>::Node::default());
    assert!(ReproList::insert_after(&mut *head, t.clone()));
    semihosting::println!("REPRO evidence head_live=1");
    semihosting::println!("REPRO control ok");
    let mut t2 = t.clone();
    let ok = ReproList::detach(&mut t2);
    semihosting::println!("REPRO evidence detach={}", ok);
    drop(t2);
    drop(head);
    semihosting::println!("REPRO after");
}
