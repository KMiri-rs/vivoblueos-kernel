// ListHead::owner (typed_ilist.rs:130-133) and AtomicListHead::owner
// (typed_atomic_ilist.rs:61-64) subtract the adapter offset from the address
// of any head and return &T, also for a head that is not embedded in a T.
extern crate alloc;
use alloc::boxed::Box;
use blueos_infra::{
    list::typed_atomic_ilist::AtomicListHead, list::typed_ilist::ListHead,
};
use blueos_test_macro::test;

#[repr(C)]
pub struct ReproFoo {
    pub head: [u8; 8],
    pub lh: ListHead<ReproFoo, ReproAdapter>,
    pub tail: [u8; 8],
    pub id: usize,
}

blueos_infra::impl_simple_intrusive_adapter!(ReproAdapter, ReproFoo, lh);

// poc1: ListHead::new() is a pub const fn, so a head can exist outside a Foo.
#[test]
fn poc1_list_head_owner_standalone() {
    let h = Box::new(ListHead::<ReproFoo, ReproAdapter>::new());
    semihosting::println!("REPRO evidence head_addr={:#x}", &*h as *const _ as usize);
    semihosting::println!("REPRO evidence offset={}", core::mem::offset_of!(ReproFoo, lh));
    semihosting::println!("REPRO trigger");
    let r = h.owner();
    let _ = r.head[0];
    semihosting::println!("REPRO after");
}

#[repr(C)]
pub struct ReproBar {
    pub head: [u8; 8],
    pub lh: AtomicListHead<ReproBar, ReproBarAdapter>,
    pub tail: [u8; 8],
    pub id: usize,
}

blueos_infra::impl_simple_intrusive_adapter!(ReproBarAdapter, ReproBar, lh);

// poc2: the same on AtomicListHead::owner (typed_atomic_ilist.rs:61-64).
#[test]
fn poc2_atomic_list_head_owner_standalone() {
    let h = Box::new(AtomicListHead::<ReproBar, ReproBarAdapter>::new());
    semihosting::println!("REPRO evidence head_addr={:#x}", &*h as *const _ as usize);
    semihosting::println!("REPRO evidence offset={}", core::mem::offset_of!(ReproBar, lh));
    semihosting::println!("REPRO trigger");
    let r = h.owner();
    let _ = r.head[0];
    semihosting::println!("REPRO after");
}

// Control: the head is embedded at the adapter offset, as the iterators use it.
#[test]
fn control1_owner_on_embedded_head() {
    let f = Box::new(ReproFoo {
        head: [0; 8],
        lh: ListHead::new(),
        tail: [0; 8],
        id: 7,
    });
    semihosting::println!("REPRO control ok");
    let r = f.lh.owner();
    semihosting::println!("REPRO evidence id={}", r.id);
    semihosting::println!("REPRO after");
}
