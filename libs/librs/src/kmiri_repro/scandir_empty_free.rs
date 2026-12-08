// when scandir selects no entries, vec is empty, shrink_to_fit drops its
// buffer, and `vec.leak().as_mut_ptr()` is the alignment value 8. The caller
// must still free(*namelist) per POSIX, which hands 8 to free().
use crate::c_str::CStr;
use crate::direct::scandir;
use crate::stdlib::malloc::free;
use blueos_test_macro::test;
use core::ffi::{c_int, c_void};

extern "C" fn reject_all(_entry: *const libc::dirent) -> c_int {
    0
}

// Accept and initialize the padding bytes the kernel leaves uninitialized
// (known #595), so the control does not stop on that unrelated UB.
extern "C" fn accept_init(entry: *const libc::dirent) -> c_int {
    let p = entry as *mut u8;
    unsafe {
        p.add(2).write(0);
        p.add(3).write(0);
        p.add(11).write(0);
    }
    1
}

#[test]
fn poc1_scandir_empty_then_free() {
    let path = CStr::from_bytes_with_nul(b"/\0").unwrap();
    let mut namelist: *mut *mut libc::dirent = core::ptr::null_mut();
    println!("REPRO trigger scandir / reject-all");
    // SAFETY: conforming POSIX call: a live path string and a live namelist slot.
    let count = unsafe { scandir(path.as_ptr(), &mut namelist, Some(reject_all), None) };
    println!("REPRO evidence count={} namelist={:#x}", count, namelist as usize);
    // POSIX: the caller shall free the array, also when the count is 0.
    // SAFETY: this is the pointer scandir stored, released as POSIX requires.
    unsafe { free(namelist as *mut c_void) };
    println!("REPRO after free");
}

#[test]
fn control1_scandir_nonempty_then_free() {
    let path = CStr::from_bytes_with_nul(b"/\0").unwrap();
    let mut namelist: *mut *mut libc::dirent = core::ptr::null_mut();
    println!("REPRO control ok scandir / accept-all");
    // SAFETY: conforming POSIX call with a live path and namelist slot.
    let count = unsafe { scandir(path.as_ptr(), &mut namelist, Some(accept_init), None) };
    println!("REPRO evidence count={} namelist={:#x}", count, namelist as usize);
    if count > 0 {
        unsafe {
            for i in 0..count as usize {
                free(*namelist.add(i) as *mut c_void);
            }
            free(namelist as *mut c_void);
        }
    }
    println!("REPRO after free");
}
