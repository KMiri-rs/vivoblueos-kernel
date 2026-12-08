// Adapter is a safe public trait (intrusive.rs:17-19) whose offset() is
// trusted by MinHeap::push (iheap.rs:278-279) through node_of_mut
// (iheap.rs:125-128). An adapter that does not name a real MinHeapNode field
// makes push form a &mut MinHeapNode that is larger than the value and is not
// backed by a node; push then reads node.parent / node.link out of bounds.
extern crate alloc;
use blueos_infra::{iheap::MinHeap, impl_simple_intrusive_adapter, intrusive::Adapter};
use blueos_test_macro::test;

// A safe impl that returns an offset with no MinHeapNode behind it. The tree
// under test uses the newer `const impl` form for a const trait.
struct Bad;
const impl Adapter<u64> for Bad {
    fn offset() -> usize {
        0
    }
}

struct Far;
const impl Adapter<u64> for Far {
    fn offset() -> usize {
        1024
    }
}

#[test]
fn poc1_bad_adapter_offset_zero() {
    semihosting::println!(
        "REPRO evidence node_size={} value_size=8 offset={}",
        core::mem::size_of::<blueos_infra::iheap::MinHeapNode<u64, Bad>>(),
        Bad::offset()
    );
    let mut heap = MinHeap::<u64, Bad, _>::new(|a: &u64, b: &u64| a.cmp(b));
    let mut value = 1u64;
    semihosting::println!("REPRO trigger");
    let r = heap.push(&mut value);
    semihosting::println!("REPRO after push={}", r.is_some());
}

#[test]
fn poc2_bad_adapter_offset_far() {
    semihosting::println!("REPRO evidence offset={}", Far::offset());
    let mut heap = MinHeap::<u64, Far, _>::new(|a: &u64, b: &u64| a.cmp(b));
    let mut value = 1u64;
    semihosting::println!("REPRO trigger");
    let r = heap.push(&mut value);
    semihosting::println!("REPRO after push={}", r.is_some());
}

// Control: an adapter that names a real MinHeapNode field of the value type.
struct Good {
    node: blueos_infra::iheap::MinHeapNode<Good, GoodAd>,
    val: u64,
}

impl_simple_intrusive_adapter!(GoodAd, Good, node);

#[test]
fn control1_real_adapter() {
    semihosting::println!(
        "REPRO evidence node_size={} offset={}",
        core::mem::size_of::<blueos_infra::iheap::MinHeapNode<Good, GoodAd>>(),
        GoodAd::offset()
    );
    let mut heap = MinHeap::<Good, GoodAd, _>::new(|a: &Good, b: &Good| a.val.cmp(&b.val));
    let mut g = Good {
        node: blueos_infra::iheap::MinHeapNode::new(),
        val: 1,
    };
    semihosting::println!("REPRO control trigger");
    let r = heap.push(&mut g);
    semihosting::println!("REPRO control ok pushed={}", r.is_some());
}
