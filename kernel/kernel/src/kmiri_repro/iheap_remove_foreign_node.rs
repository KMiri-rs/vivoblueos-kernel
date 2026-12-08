// `MinHeap::remove` (infra/src/iheap.rs:543) takes an
// `IouMinHeapNodeMut<'_, T, A>` and `is_linked_in_heap` (iheap.rs:460) only
// inspects `node.parent`. A non-root node of heap A therefore passes heap B's
// membership test, so B's `inner_remove` cross-links A's node into B's tree.
// After the values of heap B are freed, heap A still points at them and a
// later `A.iter()` reads freed memory.
extern crate alloc;

use alloc::boxed::Box;
use blueos_infra::iheap::{MinHeap, MinHeapNode};
use blueos_test_macro::test;

pub struct ReproFoo {
    pub node: MinHeapNode<ReproFoo, ReproAdapter>,
    pub val: usize,
}

blueos_infra::impl_simple_intrusive_adapter!(ReproAdapter, ReproFoo, node);

fn cmp(l: &ReproFoo, r: &ReproFoo) -> core::cmp::Ordering {
    l.val.cmp(&r.val)
}

fn foo(val: usize) -> Box<ReproFoo> {
    Box::new(ReproFoo {
        node: MinHeapNode::new(),
        val,
    })
}

#[test]
fn poc1_cross_heap_remove_then_read() {
    let mut a = MinHeap::<ReproFoo, ReproAdapter, _>::new(cmp);
    let mut b = MinHeap::<ReproFoo, ReproAdapter, _>::new(cmp);

    // Heap A: a1 is the root, a2 is its non-root child, so a2.parent.is_some().
    let mut a1 = foo(1);
    let mut a2 = foo(2);
    let a2_addr = &*a2 as *const ReproFoo as usize;
    drop(a.push(&mut a1).unwrap());
    let iou_a2 = a.push(&mut a2).unwrap();

    // Heap B: two nodes, so its `last_parent` is Some and no debug assert fires.
    let mut b1 = foo(10);
    let mut b2 = foo(20);
    drop(b.push(&mut b1).unwrap());
    drop(b.push(&mut b2).unwrap());

    semihosting::println!(
        "REPRO evidence a_size={} b_size={}",
        a.size(),
        b.size()
    );
    semihosting::println!(
        "REPRO evidence a_peek={:#x} a2={:#x} a2_non_root={}",
        a.peek().map(|v| v as *const ReproFoo as usize).unwrap_or(0),
        a2_addr,
        a.peek().map(|v| v as *const ReproFoo as usize).unwrap_or(0) != a2_addr
    );
    semihosting::println!("REPRO trigger");
    // The token belongs to heap A; heap B still accepts it.
    drop(b.remove(iou_a2));
    semihosting::println!(
        "REPRO evidence after_cross_remove b_size={}",
        b.size()
    );

    // Free heap B's values. Heap A now holds a pointer to the freed b2.
    drop(b1);
    drop(b2);
    semihosting::println!("REPRO evidence b_values_dropped=true");

    // Walk heap A: the second node is the freed b2.
    let mut sum = 0usize;
    let mut count = 0usize;
    for v in a.iter() {
        sum = sum.wrapping_add(v.val);
        count += 1;
    }
    semihosting::println!("REPRO evidence iter_count={} sum={}", count, sum);
    semihosting::println!("REPRO after");
}

// Same cross-link, but the freed node is consumed by `A.pop()`, so the
// use-after-free happens inside `inner_remove`/`node_at` (iheap.rs:467/469).
#[test]
fn poc2_cross_heap_remove_then_pop() {
    let mut a = MinHeap::<ReproFoo, ReproAdapter, _>::new(cmp);
    let mut b = MinHeap::<ReproFoo, ReproAdapter, _>::new(cmp);
    let mut a1 = foo(1);
    let mut a2 = foo(2);
    drop(a.push(&mut a1).unwrap());
    let iou_a2 = a.push(&mut a2).unwrap();
    let mut b1 = foo(10);
    let mut b2 = foo(20);
    drop(b.push(&mut b1).unwrap());
    drop(b.push(&mut b2).unwrap());
    semihosting::println!("REPRO trigger");
    drop(b.remove(iou_a2));
    drop(b1);
    drop(b2);
    semihosting::println!("REPRO evidence b_values_dropped=true");
    a.pop();
    semihosting::println!("REPRO after");
}

// Control: the same two heaps, but the A token is removed from A, not from B.
#[test]
fn control1_remove_from_own_heap() {
    let mut a = MinHeap::<ReproFoo, ReproAdapter, _>::new(cmp);
    let mut b = MinHeap::<ReproFoo, ReproAdapter, _>::new(cmp);
    let mut a1 = foo(1);
    let mut a2 = foo(2);
    drop(a.push(&mut a1).unwrap());
    let iou_a2 = a.push(&mut a2).unwrap();
    let mut b1 = foo(10);
    let mut b2 = foo(20);
    drop(b.push(&mut b1).unwrap());
    drop(b.push(&mut b2).unwrap());
    semihosting::println!("REPRO control ok");
    drop(a.remove(iou_a2));
    drop(b1);
    drop(b2);
    let mut count = 0usize;
    for _v in a.iter() {
        count += 1;
    }
    semihosting::println!("REPRO evidence iter_count={}", count);
    semihosting::println!("REPRO after");
}
