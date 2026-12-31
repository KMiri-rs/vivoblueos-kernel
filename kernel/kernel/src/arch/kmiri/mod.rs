// Copyright (c) 2025 vivo Mobile Communication Co., Ltd.
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//       http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! The architecture layer for running the kernel inside the KMiri
//! interpreter. It is written against KMiri's machine primitives only: what a
//! native layer does with inline assembly (the interrupt enable bit, the CPU
//! id, the context switch, waiting for an interrupt) is a primitive here.
//! Nothing of a real processor is in it, whichever one the kernel is compiled
//! for. Nothing else calls KMiri: `boards/kmiri` calls functions of this layer.

pub(crate) mod irq;
pub(crate) mod memory_hooks;

use crate::{
    irq as sysirq, scheduler, scheduler::ContextSwitchHookHolder, thread, thread::Thread,
    types::Arc,
};
use core::{
    cell::Cell,
    sync::atomic::{compiler_fence, Ordering},
};

const NUM_CORES: usize = blueos_kconfig::CONFIG_NUM_CORES as usize;

unsafe extern "Rust" {
    // The DMA layer of the virtio drivers calls these where it gives memory to a
    // device and takes it back. The device reads the memory (`direction` 0),
    // writes it (1), or both (2).
    #[cfg(virtio)]
    pub(crate) fn kern_miri_dma_map(daddr: usize, ptr: *mut u8, len: usize, direction: usize);
    #[cfg(virtio)]
    pub(crate) fn kern_miri_dma_unmap(daddr: usize, len: usize);

    fn kern_miri_irq_is_enabled() -> bool;
    fn kern_miri_irq_disable();
    fn kern_miri_irq_enable();
    fn kern_miri_current_cpu() -> usize;
    fn kern_miri_context_create(
        func: fn(usize),
        arg: usize,
        stack_end: usize,
        stack_size: usize,
    ) -> usize;
    fn kern_miri_context_switch(thread: usize);
    fn kern_miri_jump(pc: usize, regs: *const usize, nregs: usize) -> !;
    fn kern_miri_register_irq_entry(entry: fn(u32, u32));
    fn kern_miri_wait_for_interrupt(enable_irq: bool);
    fn kern_miri_ipi_send(cpu: usize);
    fn kern_miri_start_cpu(
        cpu: usize,
        entry: fn(usize),
        arg: usize,
        stack_end: usize,
        stack_size: usize,
    );
    fn kern_miri_time_now() -> u64;
    fn kern_miri_timer_set(deadline: u64);
    fn kern_miri_power_off(code: u32) -> !;
}

// Set in an interrupt, consumed on the way out of it.
static mut PENDING_SWITCH_CONTEXT: [Cell<bool>; NUM_CORES] =
    [const { Cell::new(false) }; NUM_CORES];

#[inline]
pub(crate) extern "C" fn pend_switch_context() {
    if !sysirq::is_in_irq() {
        scheduler::relinquish_me();
        return;
    }
    let level = disable_local_irq_save();
    let id = current_cpu_id();
    unsafe { PENDING_SWITCH_CONTEXT[id].set(true) };
    enable_local_irq_restore(level);
}

#[inline]
pub(crate) extern "C" fn claim_switch_context() -> bool {
    let level = disable_local_irq_save();
    let id = current_cpu_id();
    let ok = unsafe { PENDING_SWITCH_CONTEXT[id].get() };
    unsafe { PENDING_SWITCH_CONTEXT[id].set(false) };
    enable_local_irq_restore(level);
    ok
}

#[inline]
pub(crate) extern "C" fn local_irq_enabled() -> bool {
    unsafe { kern_miri_irq_is_enabled() }
}

#[inline]
pub(crate) extern "C" fn disable_local_irq() {
    compiler_fence(Ordering::SeqCst);
    unsafe { kern_miri_irq_disable() };
}

#[inline]
pub(crate) extern "C" fn enable_local_irq() {
    unsafe { kern_miri_irq_enable() };
    compiler_fence(Ordering::SeqCst);
}

// The saved level is whether interrupts were on.
#[inline]
pub(crate) extern "C" fn disable_local_irq_save() -> usize {
    compiler_fence(Ordering::SeqCst);
    let old = local_irq_enabled();
    unsafe { kern_miri_irq_disable() };
    old as usize
}

#[inline]
pub(crate) extern "C" fn enable_local_irq_restore(old: usize) {
    if old != 0 {
        unsafe { kern_miri_irq_enable() };
    } else {
        unsafe { kern_miri_irq_disable() };
    }
    compiler_fence(Ordering::SeqCst);
}

// `false`: waiting does not turn interrupts on.
#[inline]
pub(crate) extern "C" fn idle() {
    unsafe { kern_miri_wait_for_interrupt(false) };
}

// An address inside the current stack: that of a local of this function.
#[inline(never)]
pub extern "C" fn current_sp() -> usize {
    let marker = 0u8;
    core::ptr::addr_of!(marker).addr()
}

#[inline(always)]
pub(crate) extern "C" fn current_cpu_id() -> usize {
    unsafe { kern_miri_current_cpu() }
}

// Wakes `cpu` if it waits for an interrupt.
pub(crate) extern "C" fn send_ipi(cpu: usize) {
    unsafe { kern_miri_ipi_send(cpu) };
}

// Each kernel thread runs on an interpreter thread of its own, created when the
// kernel first switches to it. The `Context` at a thread's `saved_sp` says how
// it goes on.

// Whether interrupts were on when the CPU entered the switch or the interrupt
// it is in. It is a state of the CPU, not of a thread: the thread switched to
// leaves with what the thread before it entered with.
static mut SAVED_IRQ_ENABLE: [Cell<bool>; NUM_CORES] = [const { Cell::new(false) }; NUM_CORES];

// The switch in flight on each CPU, `(hook, old_sp)`: left by the thread
// switching away for the thread switched to, which runs the hook as native code
// runs it on the next thread's stack.
static mut SWITCH_IN_FLIGHT: [Cell<(*mut ContextSwitchHookHolder, usize)>; NUM_CORES] =
    [const { Cell::new((core::ptr::null_mut(), 0)) }; NUM_CORES];

// The interpreter thread running on each CPU.
static mut RUNNING_THREAD: [Cell<usize>; NUM_CORES] = [const { Cell::new(0) }; NUM_CORES];

// Enters a switch: interrupts go off, and the switch counts as an interrupt
// level, as where a trap does it.
fn enter_switch() {
    compiler_fence(Ordering::SeqCst);
    let id = current_cpu_id();
    unsafe { SAVED_IRQ_ENABLE[id].set(local_irq_enabled()) };
    unsafe { kern_miri_irq_disable() };
    sysirq::enter_irq();
}

// Leaves the switch or the interrupt that the CPU is in.
fn leave_irq_level() {
    sysirq::leave_irq();
    let id = current_cpu_id();
    enable_local_irq_restore(unsafe { SAVED_IRQ_ENABLE[id].get() } as usize);
}

// Runs on the thread switched to: the hook, then the way out of the switch.
// Returns the context to go on from.
fn finish_switch() -> usize {
    let id = current_cpu_id();
    let (hook, old_sp) = unsafe { SWITCH_IN_FLIGHT[id].get() };
    let sp = scheduler::save_context_finish_hook(unsafe { &mut *hook }, old_sp);
    leave_irq_level();
    sp
}

// Entry of the interpreter thread of a kernel thread that never ran: finishes
// the switch to it, then continues at the entry of its initial context.
fn start_thread(ctx_addr: usize) {
    let sp = finish_switch();
    debug_assert_eq!(sp, ctx_addr);
    let ctx = unsafe { &*core::ptr::with_exposed_provenance::<Context>(sp) };
    unsafe { kern_miri_jump(ctx.pc, ctx.args.as_ptr(), ctx.args.len()) }
}

// What KMiri calls the interrupt entry for, its first argument. The second is
// the number of the line of a device.
const TIMER: u32 = 0;
const IPI: u32 = 1;

// One entry serves all CPUs, so CPU 0 alone registers it.
pub(crate) fn init_irq_entry() {
    if current_cpu_id() == 0 {
        unsafe { kern_miri_register_irq_entry(irq_entry) };
    }
}

// Interrupts were on, or this one would not have come in, and are off now.
fn irq_entry(kind: u32, line: u32) {
    debug_assert!(!local_irq_enabled());
    unsafe { SAVED_IRQ_ENABLE[current_cpu_id()].set(true) };
    sysirq::enter_irq();
    let switched = match kind {
        TIMER => {
            crate::time::handle_clock_interrupt();
            might_switch_context()
        }
        // Only ends the wait in `idle`.
        IPI => false,
        // The lines of the devices stay masked: their drivers poll.
        _ => unreachable!("kmiri: unexpected interrupt {kind} of line {line}"),
    };
    // A thread that switched away left the interrupt level when it was switched
    // back to (`finish_switch`).
    if !switched {
        leave_irq_level();
    }
}

// On the way out of an interrupt, gives the CPU to a ready thread of strictly
// higher priority if a switch was asked for, as the native layers do.
// Returns whether it switched.
fn might_switch_context() -> bool {
    if !claim_switch_context() {
        return false;
    }
    let old = scheduler::current_thread_ref();
    if old.preempt_count() != 0 {
        return false;
    }
    let Some(next) =
        scheduler::next_preferred_thread(old.priority(), scheduler::PreferMode::StrictHigher)
    else {
        return false;
    };
    debug_assert_eq!(next.state(), thread::READY);
    debug_assert_ne!(Thread::id(old), Thread::id(&next));
    let mut hook = ContextSwitchHookHolder::new(next);
    if Thread::id(old) == Thread::id(scheduler::current_idle_thread_ref()) {
        let res = old.transfer_state(thread::RUNNING, thread::READY);
        debug_assert_eq!(res, Ok(()));
    } else {
        let res = scheduler::queue_ready_thread(thread::RUNNING, unsafe { Arc::clone_from(old) });
        debug_assert_eq!(res, Ok(()));
    };
    switch(&mut hook);
    true
}

pub(crate) extern "C" fn switch_context_with_hook(hook: *mut ContextSwitchHookHolder) {
    enter_switch();
    switch(hook);
}

// The switch, with interrupts off: saves the context, moves to the next thread,
// and once switched back runs the hook left for this thread and the way out.
fn switch(hook: *mut ContextSwitchHookHolder) {
    let id = current_cpu_id();
    let mut ctx = Context::default();
    ctx.thread = unsafe { RUNNING_THREAD[id].get() };
    let old_sp = (&raw mut ctx).expose_provenance();
    let next = unsafe { (*hook).next_thread() };
    let next_sp = scheduler::spin_until_ready_to_run(next);
    unsafe { SWITCH_IN_FLIGHT[id].set((hook, old_sp)) };
    let next_ctx = unsafe { &*core::ptr::with_exposed_provenance::<Context>(next_sp) };
    let thread = if next_ctx.thread == 0 {
        // Below its initial context, the rest of the stack is the thread's.
        let stack_size = next_sp - next.stack_base();
        unsafe { kern_miri_context_create(start_thread, next_sp, next_sp, stack_size) }
    } else if next_ctx.pc == 0 {
        next_ctx.thread
    } else {
        unimplemented!(
            "kmiri: resuming a context at a changed return address {:#x}",
            next_ctx.pc
        );
    };
    unsafe { RUNNING_THREAD[id].set(thread) };
    unsafe { kern_miri_context_switch(thread) };
    // Switched back to: the thread that switched here left its hook to run.
    let sp = finish_switch();
    debug_assert_eq!(sp, old_sp);
    core::hint::black_box(&mut ctx);
}

#[allow(clippy::empty_loop)]
pub(crate) extern "C" fn restore_context_with_hook(hook: *mut ContextSwitchHookHolder) -> ! {
    switch_context_with_hook(hook);
    unreachable!("Should have switched to another thread");
}

// Continues at `cont`, which does not return.
fn enter_schedule(cont: usize) {
    unsafe { kern_miri_jump(cont, core::ptr::null(), 0) }
}

// Continues at `cont` on the stack of the current (idle) thread. The boot
// context is never resumed.
pub(crate) extern "C" fn start_schedule(cont: extern "C" fn() -> !) {
    let current = scheduler::current_thread_ref();
    current.reset_saved_sp();
    let sp = current.saved_sp();
    let stack_size = sp - current.stack_base();
    let thread = unsafe { kern_miri_context_create(enter_schedule, cont as usize, sp, stack_size) };
    unsafe { RUNNING_THREAD[current_cpu_id()].set(thread) };
    unsafe { kern_miri_context_switch(thread) };
}

pub(crate) extern "C" fn switch_stack(
    _to_sp: usize,
    _cont: extern "C" fn(sp: usize, old_sp: usize),
) -> ! {
    unimplemented!("kmiri: switch_stack");
}

// How a thread that does not run goes on. The kernel's thread code builds the
// one of a new thread at the top of its stack.
#[repr(C, align(16))]
#[derive(Default, Debug)]
pub(crate) struct Context {
    // The interpreter thread to switch to, 0 for a thread that never ran.
    thread: usize,
    // Where a new thread starts, with `args`. 0 in the context of a thread that
    // switched away: it goes on in `switch`.
    pc: usize,
    args: [usize; 8],
}

impl Context {
    #[inline]
    pub(crate) fn init(&mut self) -> &mut Self {
        self
    }

    #[inline(never)]
    pub(crate) fn set_return_address(&mut self, pc: usize) -> &mut Self {
        self.pc = pc;
        self
    }

    #[inline(never)]
    pub(crate) fn set_arg(&mut self, index: usize, val: usize) -> &mut Self {
        if let Some(arg) = self.args.get_mut(index) {
            *arg = val;
        }
        self
    }
}

// The entry of the interpreter, `miri_start`, which continues with `$cont` as
// `_start` does natively: on every CPU, each on its own boot stack,
// `BOOT_STACK_SIZE` bytes below `$stack_end - cpu * BOOT_STACK_SIZE`. KMiri runs
// the entry on CPU 0 only, so CPU 0 starts the others there first, before it
// touches any shared state (starting a CPU orders only what came before it).
#[macro_export]
macro_rules! arch_bootstrap {
    ($stack_start:path, $stack_end:path, $cont:path) => {
        #[unsafe(no_mangle)]
        fn miri_start(argc: isize, argv: *const *const u8) -> isize {
            // SAFETY: These are the arguments of `miri_start`.
            unsafe { $crate::arch::kmiri::take_boot_info(argc, argv) };
            fn secondary_cpu(_: usize) {
                $cont();
            }
            let stack_end = core::ptr::addr_of!($stack_end) as usize;
            $crate::arch::kmiri::start_secondary_cpus(stack_end, secondary_cpu);
            $cont();
            0
        }
    };
}

/// What KMiri tells the kernel when it starts it (KMiri's `src/mirch/boot_info.rs`), as an array
/// of words.
static BOOT_INFO: core::sync::atomic::AtomicPtr<usize> =
    core::sync::atomic::AtomicPtr::new(core::ptr::null_mut());

/// Keeps what follows the null pointer at the end of the arguments of `miri_start`.
///
/// # Safety
///
/// They are the arguments of `miri_start`.
pub unsafe fn take_boot_info(argc: isize, argv: *const *const u8) {
    let info = unsafe { *argv.offset(argc + 1) } as *mut usize;
    assert_eq!(unsafe { *info }, 1, "boot information of another KMiri");
    BOOT_INFO.store(info, Ordering::Release);
}

/// The devices of the machine, all of them virtio over MMIO: the physical address
/// and the length of the registers of each.
#[cfg(virtio)]
pub(crate) fn virtio_mmio_devices() -> impl Iterator<Item = (usize, usize)> {
    let info = BOOT_INFO.load(Ordering::Acquire);
    // SAFETY: Words 6 and 7 are a pointer to the entries of the devices and their
    // number. They stay valid and unchanged.
    let (entries, count) = unsafe { (*info.add(6).cast::<*const [usize; 3]>(), *info.add(7)) };
    (0..count).map(move |i| {
        // SAFETY: As above; `i` is below the number of entries.
        let [base, size, _line] = unsafe { *entries.add(i) };
        (base, size)
    })
}

/// Shows the `len` bytes at `ptr` on the console, a UART that is always ready.
#[unsafe(no_mangle)]
unsafe extern "Rust" fn kmiri_console_write(ptr: *const u8, len: usize) {
    let info = BOOT_INFO.load(Ordering::Acquire);
    let register = unsafe { *info.add(12).cast::<*mut u8>() };
    for i in 0..len {
        unsafe { register.write_volatile(*ptr.add(i)) };
    }
}

/// The kernel command line, null without one; its length goes to `len`.
#[unsafe(no_mangle)]
unsafe extern "Rust" fn kmiri_cmdline(len: *mut usize) -> *const u8 {
    let info = BOOT_INFO.load(Ordering::Acquire);
    unsafe {
        *len = *info.add(9);
        *info.add(8).cast::<*const u8>()
    }
}

/// Turns the machine off with the exit status `code`.
#[unsafe(no_mangle)]
unsafe extern "Rust" fn kmiri_power_off(code: u32) -> ! {
    unsafe { kern_miri_power_off(code) }
}

/// The time of the machine, in nanoseconds.
pub(crate) fn time_now() -> u64 {
    unsafe { kern_miri_time_now() }
}

/// Has the timer of this CPU go off at `deadline`, in nanoseconds; `u64::MAX` stops it.
pub(crate) fn set_timer(deadline: u64) {
    unsafe { kern_miri_timer_set(deadline) }
}

/// Per-CPU boot stack size.
pub const BOOT_STACK_SIZE: usize = 0x1000;

pub fn start_secondary_cpus(stack_end: usize, entry: fn(usize)) {
    for cpu in 1..NUM_CORES {
        let top = stack_end - cpu * BOOT_STACK_SIZE;
        unsafe { kern_miri_start_cpu(cpu, entry, cpu, top, BOOT_STACK_SIZE) };
    }
}
