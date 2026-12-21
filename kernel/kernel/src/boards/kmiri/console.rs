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

//! The console of the KMiri machine as a serial port that takes every byte at
//! once: it is never busy or full, has no interrupt, and receives nothing.

use blueos_driver::uart::{InterruptType, UartConfig, UartCtrlStatus};
use blueos_hal::{
    err::{HalError, Result},
    uart::Uart,
    Configuration, Has8bitDataReg, HasFifo, HasInterruptReg, HasLineStatusReg, PlatPeri,
};

unsafe extern "Rust" {
    fn kern_miri_console_write(ptr: *const u8, len: usize);
}

pub struct Console;

impl PlatPeri for Console {}

impl Configuration<UartConfig> for Console {
    type Target = ();

    fn configure(&self, _param: &UartConfig) -> Result<()> {
        Ok(())
    }
}

impl Uart<UartConfig, (), InterruptType, UartCtrlStatus> for Console {
    fn set_break_signal(&self, _enable: bool) -> Result<()> {
        Ok(())
    }
}

impl Has8bitDataReg for Console {
    fn read_data8(&self) -> Result<u8> {
        Err(HalError::NotReady)
    }

    fn write_data8(&self, data: u8) {
        unsafe { kern_miri_console_write(&data, 1) }
    }

    fn is_data_ready(&self) -> bool {
        false
    }
}

impl HasLineStatusReg for Console {
    fn is_bus_busy(&self) -> bool {
        false
    }
}

impl HasFifo for Console {
    fn enable_fifo(&self, _num: u8) -> Result<()> {
        Ok(())
    }

    fn is_tx_fifo_full(&self) -> bool {
        false
    }

    fn is_rx_fifo_empty(&self) -> bool {
        true
    }
}

impl HasInterruptReg for Console {
    type InterruptType = InterruptType;

    fn enable_interrupt(&self, _intr: InterruptType) {}

    fn disable_interrupt(&self, _intr: InterruptType) {}

    fn get_interrupt(&self) -> InterruptType {
        InterruptType::Unknown
    }

    fn clear_interrupt(&self, _intr: InterruptType) {}
}
