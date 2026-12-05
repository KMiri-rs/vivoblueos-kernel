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

//! The board of the KMiri machine (see `arch/kmiri`). It follows
//! qemu_riscv64: the console is an NS16550 UART whose interrupt reaches the
//! CPU through a PLIC, and the timer and inter-processor interrupts come from
//! a CLINT, at the same addresses, with the same drivers. KMiri models the
//! three devices (its machine description is KMiri-rs' `blueos/kmiri.toml`).

pub use crate::devices::clock::riscv_clock::QemuRiscvClock as ClockImpl;
use crate::{
    arch,
    arch::irq::IrqNumber,
    drivers::{ic::plic::Plic, msip::Msip},
    scheduler,
    support::SmpStagedInit,
};
use blueos_driver::uart::ns16x50::Ns16x50Isr;
use blueos_hal::{clock::Clock, isr::IsrDesc};

pub const PHYS_DRAM_BASE: usize = 0x8000_0000;
pub const PHYS_DRAM_SIZE: usize = 128 * 1024 * 1024;
const PLIC_BASE: usize = 0x0c00_0000;
const NS16550_UART0_BASE: u32 = 0x1000_0000;
const NS16550_UART0_IRQNUM: IrqNumber = IrqNumber::new(10);

pub(crate) static PLIC: Plic = Plic::new(PLIC_BASE);

// As qemu_riscv64, which also takes the trap context, `mcause` and `mtval`
// and does not use them.
pub(crate) fn handle_plic_irq() {
    let cpu_id = arch::current_cpu_id();
    let irq = PLIC.claim(cpu_id);
    if irq == 10 {
        UART0_ISR.service_isr();
    }
    PLIC.complete(cpu_id, irq);
}

static STAGING: SmpStagedInit = SmpStagedInit::new();

// As qemu_riscv64.
pub(crate) fn init() {
    assert!(!arch::local_irq_enabled());
    STAGING.run(0, true, crate::boot::init_runtime);
    STAGING.run(1, true, crate::boot::init_heap);
    STAGING.run(2, false, arch::init_vector_table);
    STAGING.run(3, false, ClockImpl::stop);
    // From now on, all work will be done by core 0.
    if arch::current_cpu_id() != 0 {
        scheduler::wait_and_then_start_schedule();
        unreachable!("Secondary cores should have jumped to the scheduler");
    }
    // Enable UART0 in PLIC.
    PLIC.enable(
        arch::current_cpu_id(),
        u32::try_from(usize::from(NS16550_UART0_IRQNUM))
            .expect("usize(64 bits) converts to u32 failed"),
    );
    // Set UART0 priority in PLIC.
    PLIC.set_priority(
        u32::try_from(usize::from(NS16550_UART0_IRQNUM))
            .expect("usize(64 bits) converts to u32 failed"),
        1,
    );
}

crate::define_peripheral! {
    (console_uart, blueos_driver::uart::ns16x50::Ns16x50,
     blueos_driver::uart::ns16x50::Ns16x50::new(NS16550_UART0_BASE as _)),
}

crate::define_pin_states!(None);

type MyMsip = Msip<0x0200_0000>;

#[inline(always)]
pub(crate) fn send_ipi(hart: usize) {
    MyMsip::send_ipi(hart)
}

#[inline(always)]
pub(crate) fn clear_ipi(hart: usize) {
    MyMsip::clear_ipi(hart)
}

static UART0_ISR: Ns16x50Isr<{ NS16550_UART0_BASE as usize }, crate::drivers::serial::Serial> =
    Ns16x50Isr::new(
        &crate::drivers::serial::TTY_SERIAL,
        Some(crate::drivers::serial::Serial::xmitchars),
        Some(crate::drivers::serial::Serial::recvchars),
    );
