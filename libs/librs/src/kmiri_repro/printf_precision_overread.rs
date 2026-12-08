// the `%s` arm of printf (libs/librs/src/stdio/printf.rs:969) loads
// `*ptr.add(len)` before it tests `len < max`:
//
//     while unsafe { *ptr.add(len) } != 0 && len < max {
//
// With a precision equal to the length of an array that has no terminating
// NUL, the loads of indexes 0..max-1 all see non-NUL bytes, `len` reaches
// `max`, and the next condition evaluation loads index `max`, one past the
// array. C11 7.21.6.1 p8 requires the array to contain a null character only
// when the precision is omitted or greater than the size of the array, so a
// 3-byte array with `%.3s` is a conforming call.
use blueos_test_macro::test;
use libc::{c_char, c_int};

// The claim's trigger: `%.3s` on a 3-byte array with no terminator.
#[test]
fn poc1_snprintf_precision_reads_past_array() {
    let mut src: [c_char; 3] = [b'a' as c_char, b'b' as c_char, b'c' as c_char];
    let mut dst = [0 as c_char; 8];
    semihosting::println!(
        "REPRO evidence src={:p} len=3 precision=3 (no NUL in the array)",
        src.as_ptr()
    );
    semihosting::println!("REPRO trigger snprintf(%.3s, three bytes)");
    // SAFETY: `dst` is a valid 8-byte destination, the format is a
    // NUL-terminated string and `src` points to the initial element of a
    // 3-byte array. C11 7.21.6.1 does not require a NUL in the array when the
    // precision is not greater than its size, which is the case here.
    let ret: c_int = unsafe {
        crate::stdio::snprintf(
            dst.as_mut_ptr(),
            dst.len(),
            b"%.3s\0".as_ptr() as *const c_char,
            src.as_ptr() as *const c_char,
        )
    };
    semihosting::println!("REPRO after ret={}", ret);
}

// Control: the same call with a precision of 2. The loop stops at
// len == max while the last load is still inside the 3-byte array.
#[test]
fn control1_snprintf_precision_in_range() {
    let mut src: [c_char; 3] = [b'a' as c_char, b'b' as c_char, b'c' as c_char];
    let mut dst = [0 as c_char; 8];
    semihosting::println!("REPRO control ok before snprintf(%.2s)");
    // SAFETY: as poc1, with a precision below the array length, so the
    // loop's last load is in bounds.
    let ret: c_int = unsafe {
        crate::stdio::snprintf(
            dst.as_mut_ptr(),
            dst.len(),
            b"%.2s\0".as_ptr() as *const c_char,
            src.as_ptr() as *const c_char,
        )
    };
    semihosting::println!("REPRO control ok after ret={} dst={:?}", ret, &dst);
}
