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

//! The memory hooks of the allocator (`allocator/memory_hooks.rs`, which says
//! when each is called) for KMiri: it keeps track of the objects on the heap,
//! and checks every access against the bounds and the lifetime of its object.

unsafe extern "Rust" {
    fn kern_miri_object_born(ptr: *mut u8, size: usize, align: usize) -> *mut u8;
    fn kern_miri_object_died(ptr: *mut u8, size: usize, align: usize) -> *mut u8;
    fn kern_miri_object_realloc_begin(ptr: *mut u8) -> *mut u8;
    fn kern_miri_object_realloc_end(
        old: *mut u8,
        new: *mut u8,
        size: usize,
        align: usize,
    ) -> *mut u8;
}

pub(crate) fn object_allocated(ptr: *mut u8, size: usize, align: usize) -> *mut u8 {
    if ptr.is_null() {
        return ptr;
    }
    // SAFETY: The allocator just handed out `ptr` for this size and alignment.
    unsafe { kern_miri_object_born(ptr, size, align) }
}

/// What KMiri takes for both size and alignment if they are unknown.
const LAYOUT_UNKNOWN: (usize, usize) = (usize::MAX, usize::MAX);

/// KMiri reports a `layout` other than the one the object was allocated with.
pub(crate) fn object_freed(ptr: *mut u8, layout: Option<(usize, usize)>) -> *mut u8 {
    let (size, align) = layout.unwrap_or(LAYOUT_UNKNOWN);
    // SAFETY: The caller frees the object at `ptr`.
    unsafe { kern_miri_object_died(ptr, size, align) }
}

pub(crate) fn object_realloc_begin(ptr: *mut u8) -> *mut u8 {
    // SAFETY: The caller resizes the object at `ptr`.
    unsafe { kern_miri_object_realloc_begin(ptr) }
}

pub(crate) fn object_realloc_end(old: *mut u8, new: *mut u8, size: usize, align: usize) -> *mut u8 {
    // SAFETY: `object_realloc_begin(old)` came before, and the allocator
    // returned `new`.
    unsafe { kern_miri_object_realloc_end(old, new, size, align) }
}
