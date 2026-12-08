// IRwLock::this_mut (tinyrwlock.rs:839-842) derives &mut T from a shared
// &self by subtracting the adapter offset, and IRwLock::write (tinyrwlock.rs:
// 846-852) hands that reference out through RwLockWriteGuard.
extern crate alloc;
use alloc::boxed::Box;
use blueos_infra::tinyrwlock::IRwLock;
use blueos_test_macro::test;

#[repr(C)]
pub struct ReproNode {
    pub pad: [u8; 8],
    pub lock: IRwLock<ReproNode, ReproAdapter>,
    pub val: usize,
}

blueos_infra::impl_simple_intrusive_adapter!(ReproAdapter, ReproNode, lock);

// poc1: the claimed trigger -- write() on a lock that is embedded at the
// adapter offset. Only the aliasing model can object to the &mut T that
// covers the live &IRwLock.
#[test]
fn poc1_write_on_embedded_lock() {
    let n = Box::new(ReproNode { pad: [0; 8], lock: IRwLock::new(), val: 1 });
    semihosting::println!("REPRO evidence offset={}", core::mem::offset_of!(ReproNode, lock));
    semihosting::println!("REPRO trigger");
    let mut g = n.lock.write();
    g.val += 1;
    drop(g);
    semihosting::println!("REPRO after val={}", n.val);
}

// poc2: the same safe method on a lock that is not embedded in a T at the
// adapter offset. new() is a pub const fn, so this is a legal value; the
// subtraction at tinyrwlock.rs:841 leaves the 8-byte allocation.
#[test]
fn poc2_write_on_standalone_lock() {
    let lock = Box::new(IRwLock::<ReproNode, ReproAdapter>::new());
    semihosting::println!("REPRO evidence lock_addr={:#x}", &*lock as *const _ as usize);
    semihosting::println!("REPRO evidence offset={}", core::mem::offset_of!(ReproNode, lock));
    semihosting::println!("REPRO trigger");
    let mut g = lock.write();
    g.val += 1;
    semihosting::println!("REPRO after");
}

// Control for poc2: the lock is embedded where the adapter says, so the
// subtraction lands on the start of the same object.
#[test]
fn control1_write_on_embedded_lock() {
    let n = Box::new(ReproNode { pad: [0; 8], lock: IRwLock::new(), val: 1 });
    semihosting::println!("REPRO control ok");
    let mut g = n.lock.write();
    g.val += 1;
    drop(g);
    semihosting::println!("REPRO after val={}", n.val);
}
