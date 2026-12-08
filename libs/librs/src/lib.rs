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

#![allow(dropping_copy_types)]
#![cfg_attr(not(std), no_std)]
#![cfg_attr(test, feature(custom_test_frameworks))]
#![cfg_attr(test, test_runner(librs_test_runner))]
#![cfg_attr(test, reexport_test_harness_main = "librs_test_main")]
#![cfg_attr(test, no_main)]
#![feature(array_ptr_get)]
#![feature(atomic_from_mut)]
#![feature(c_size_t)]
#![feature(slice_internals)]
#![feature(ptr_as_uninit)]
#![feature(linkage)]
#![feature(lang_items)]
#![feature(thread_local)]
#![feature(box_as_ptr)]
#![feature(c_variadic)]
#![feature(sync_unsafe_cell)]
#![allow(internal_features)]
#![allow(clippy::match_overlapping_arm)]
#[macro_use]
extern crate alloc;

#[cfg(test)]
extern crate rsrt;

// We don't expose any interfaces or types externally, rust-lang/libc is doing that.
pub mod c_str;
pub mod ctype;
pub mod direct;
pub mod errno;
pub mod fcntl;
pub mod io;
pub mod iter;
pub mod misc;
pub mod mqueue;
pub mod net;
pub mod pthread;
pub mod sched;
pub mod semaphore;
pub mod signal;
pub mod startup;
pub mod stat;
pub mod stdio;
pub mod stdlib;
pub mod string;
pub mod sync;
pub mod sys_mmap;
pub mod syscall;
pub mod time;
pub mod tls;
pub mod types;
pub mod unistd;

#[unsafe(no_mangle)]
pub extern "C" fn __librs_start_main() {
    crate::stdio::init();
    crate::pthread::register_my_posix_tcb();
    // TODO: Pass argc, argv and envp?
    // TODO: Before exit, we have to check owned threads' status and recycle them.
    unsafe extern "C" {
        fn main() -> i32;
    }
    unsafe {
        main();
    }
}

// FIXME: Remove this when we have a proper libc implementation.
#[cfg(feature = "linux_emulation")]
#[path = "../tests/linux_emulation_test/utils.rs"]
pub mod utils;

#[cfg(target_arch = "arm")]
#[unsafe(no_mangle)]
#[linkage = "weak"]
pub unsafe extern "C" fn __aeabi_unwind_cpp_pr0() {
    panic!("Unwind not implemented")
}

#[unsafe(no_mangle)]
#[linkage = "weak"]
pub unsafe extern "C" fn _Unwind_Backtrace(
    _trace: *mut core::ffi::c_void,
    _arg: *mut core::ffi::c_void,
) -> core::ffi::c_int {
    todo!()
}

#[unsafe(no_mangle)]
#[linkage = "weak"]
pub unsafe extern "C" fn _Unwind_GetIP(_context: *mut core::ffi::c_void) -> core::ffi::c_int {
    todo!()
}

#[cfg(test)]
use semihosting::println;

// Name-based test selection as in the kernel's
// kernel_unittest_runner (kernel/kernel/src/lib.rs), so that one test can run alone.
#[cfg(test)]
pub trait Testable {
    fn run(&self);
    fn name(&self) -> &'static str;
}

#[cfg(test)]
impl<T: Fn()> Testable for T {
    fn run(&self) {
        self()
    }

    fn name(&self) -> &'static str {
        let path = core::any::type_name::<T>();
        path.split_once("::").map_or(path, |(_krate, name)| name)
    }
}

#[cfg(test)]
struct Selection {
    cmdline: [u8; 256],
    len: usize,
    exact: bool,
    list: bool,
}

#[cfg(test)]
impl Selection {
    fn from_host() -> Self {
        let mut selection = Self { cmdline: [0; 256], len: 0, exact: false, list: false };
        {
            use semihosting::sys::arm_compat::{sys_get_cmdline, CommandLine};
            let mut cmdline = CommandLine { ptr: selection.cmdline.as_mut_ptr(), size: 256 };
            // SAFETY: `ptr` is valid for `size` bytes.
            if unsafe { sys_get_cmdline(&mut cmdline) }.is_ok() {
                selection.len = cmdline.size;
            }
        }
        let exact = selection.words().any(|w| w == "--exact");
        let list = selection.words().any(|w| w == "--list");
        selection.exact = exact;
        selection.list = list;
        selection
    }

    fn words(&self) -> impl Iterator<Item = &str> {
        core::str::from_utf8(&self.cmdline[..self.len])
            .unwrap_or("")
            .split_ascii_whitespace()
            .skip(1)
    }

    fn runs(&self, name: &str) -> bool {
        let mut filters = self.words().filter(|w| !w.starts_with('-')).peekable();
        !self.list
            && (filters.peek().is_none()
                || filters.any(|f| if self.exact { name == f } else { name.contains(f) }))
    }
}

#[cfg(test)]
pub fn librs_test_runner(tests: &[&dyn Testable]) {
    crate::stdio::init();
    let selection = Selection::from_host();
    if selection.list {
        for test in tests {
            println!("{}: test", test.name());
        }
    }
    println!("Librs unittest started");
    let selected = tests.iter().filter(|t| selection.runs(t.name())).count();
    println!("Running {} tests", selected);
    for test in tests.iter().filter(|t| selection.runs(t.name())) {
        test.run();
    }
    println!("Librs unittest ended");

    #[cfg(coverage)]
    blueos::coverage::write_coverage_data();
}

#[cfg(test)]
#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    pthread::register_my_posix_tcb();
    librs_test_main();
    0
}

#[cfg(test)]
mod kmiri_repro;
