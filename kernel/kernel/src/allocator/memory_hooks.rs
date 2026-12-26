// Copyright (c) 2026 vivo Mobile Communication Co., Ltd.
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

//! Hooks at the points where the kernel hands out memory and takes it back.
//!
//! An architecture can use them to keep track of what the memory is used for.
//! Hardware does not, so by default a hook does nothing and returns the pointer
//! that it is given. The allocators decide where objects go either way.

/// Does nothing: for hardware.
#[cfg(not(target_board = "kmiri"))]
mod no_op {
    /// The allocator returned `ptr` for an object of `size` bytes aligned to
    /// `align`; null if it failed. Returns the pointer to give to the caller.
    #[inline(always)]
    pub(in crate::allocator) fn object_allocated(
        ptr: *mut u8,
        _size: usize,
        _align: usize,
    ) -> *mut u8 {
        ptr
    }

    /// The object at `ptr` is about to go back to the allocator. `layout` is
    /// the size and the alignment that the caller frees it with, `None` if the
    /// caller does not tell, as with C's `free`. Returns the pointer to give to
    /// the allocator.
    #[inline(always)]
    pub(in crate::allocator) fn object_freed(
        ptr: *mut u8,
        _layout: Option<(usize, usize)>,
    ) -> *mut u8 {
        ptr
    }

    /// The allocator is about to resize the object at `ptr`. Returns the
    /// pointer to give to the allocator.
    #[inline(always)]
    pub(in crate::allocator) fn object_realloc_begin(ptr: *mut u8) -> *mut u8 {
        ptr
    }

    /// The allocator resized the object at `old`, which is now at `new` and has
    /// `size` bytes aligned to `align`, or failed (`new` is null). Returns the
    /// pointer to give to the caller.
    #[inline(always)]
    pub(in crate::allocator) fn object_realloc_end(
        _old: *mut u8,
        new: *mut u8,
        _size: usize,
        _align: usize,
    ) -> *mut u8 {
        new
    }
}

// The only place that chooses between the two.
#[cfg(target_board = "kmiri")]
pub(super) use crate::arch::memory_hooks::*;
#[cfg(not(target_board = "kmiri"))]
pub(super) use no_op::*;
