// TinyArcList's Drop is a no-op (tinyarc/mod.rs:481-490). A node pushed
// with push_back keeps prev/next pointing at the list's own sentinels, so
// dropping the list leaves them dangling and the safe TinyArcList::detach
// writes through them (tinyarc/mod.rs:370 -> typed_atomic_ilist.rs:174-192).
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

#[test]
fn poc1_detach_after_list_dropped() {
    let mut l = Box::new(ReproList::new());
    assert!(l.init());
    let t = TinyArc::new(ReproNode { id: 5, ..Default::default() });
    let t2 = t.clone();
    assert!(l.push_back(t2));
    semihosting::println!("REPRO evidence pushed=1");
    semihosting::println!("REPRO evidence list_addr={:#x}", &*l as *const _ as usize);
    semihosting::println!("REPRO trigger");
    drop(l);
    semihosting::println!("REPRO evidence list_freed=1");
    let mut t = t;
    let ok = ReproList::detach(&mut t);
    semihosting::println!("REPRO after detach={}", ok);
}

// Control: detach while the list is still alive.
#[test]
fn control1_detach_before_list_dropped() {
    let mut l = Box::new(ReproList::new());
    assert!(l.init());
    let t = TinyArc::new(ReproNode { id: 5, ..Default::default() });
    assert!(l.push_back(t.clone()));
    semihosting::println!("REPRO control ok");
    let mut t2 = t.clone();
    let ok = ReproList::detach(&mut t2);
    semihosting::println!("REPRO evidence detach={}", ok);
    drop(t2);
    drop(l);
    semihosting::println!("REPRO after");
}
