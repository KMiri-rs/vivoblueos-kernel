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

//! The board of the KMiri machine (see `arch/kmiri`): a console, the timer of
//! the machine, and RAM where KMiri's machine description
//! (`blueos/kmiri.toml` of KMiri-rs) has it. No device has an interrupt line.

mod console;

use crate::{arch, scheduler, support::SmpStagedInit};
use blueos_hal::clock::Clock;
use console::Console;

unsafe extern "Rust" {
    fn kern_miri_time_now() -> u64;
    fn kern_miri_timer_set(deadline: u64);
}

pub const PHYS_DRAM_BASE: usize = 0x8000_0000;
pub const PHYS_DRAM_SIZE: usize = 128 * 1024 * 1024;

/// The time of the machine and the timer of each CPU, both in nanoseconds.
pub struct ClockImpl;

impl Clock for ClockImpl {
    fn hz() -> u64 {
        1_000_000_000
    }

    fn estimate_current_cycles() -> u64 {
        unsafe { kern_miri_time_now() }
    }

    fn interrupt_at(moment: u64) {
        unsafe { kern_miri_timer_set(moment) }
    }

    fn stop() {
        unsafe { kern_miri_timer_set(u64::MAX) }
    }
}

static STAGING: SmpStagedInit = SmpStagedInit::new();

pub(crate) fn init() {
    assert!(!arch::local_irq_enabled());
    STAGING.run(0, true, crate::boot::init_runtime);
    STAGING.run(1, true, crate::boot::init_heap);
    STAGING.run(2, false, arch::init_irq_entry);
    STAGING.run(3, false, ClockImpl::stop);
    // From now on, all work will be done by core 0.
    if arch::current_cpu_id() != 0 {
        scheduler::wait_and_then_start_schedule();
        unreachable!("Secondary cores should have jumped to the scheduler");
    }
}

crate::define_peripheral! {
    (console_uart, Console, Console),
}

crate::define_pin_states!(None);
