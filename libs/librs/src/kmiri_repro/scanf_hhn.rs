// scanf's %n arm stores a c_int through the pointer it reads, ignoring
// the hh/h length modifier (scanf.rs:468-470). `%hhn` with a `signed char*`
// is a conforming C call and gets a 4-byte store into a 1-byte object.
use crate::println;
use blueos_test_macro::test;
use libc::{c_char, c_int, c_short};

#[test]
fn poc1_scanf_hhn_into_c_char() {
    let mut byte: c_char = 0;
    let input = b"\0";
    let fmt = b"%hhn\0";
    println!("REPRO trigger sscanf(\"\", \"%hhn\", &mut c_char)");
    // SAFETY: valid input and format C strings; the pointer is to a live
    // c_char, which is what C requires for %hhn.
    let r = unsafe {
        crate::stdio::sscanf(
            input.as_ptr() as *const c_char,
            fmt.as_ptr() as *const c_char,
            &mut byte as *mut c_char,
        )
    };
    println!("REPRO after r={} byte={}", r, byte);
}

#[test]
fn poc2_scanf_hn_into_c_short() {
    let mut two: c_short = 0;
    let input = b"\0";
    let fmt = b"%hn\0";
    println!("REPRO trigger sscanf(\"\", \"%hn\", &mut c_short)");
    // SAFETY: valid input and format C strings; the pointer is to a live
    // c_short, which is what C requires for %hn.
    let r = unsafe {
        crate::stdio::sscanf(
            input.as_ptr() as *const c_char,
            fmt.as_ptr() as *const c_char,
            &mut two as *mut c_short,
        )
    };
    println!("REPRO after r={} short={}", r, two);
}

#[test]
fn control1_scanf_n_into_c_int() {
    let mut four: c_int = 0;
    let input = b"\0";
    let fmt = b"%n\0";
    println!("REPRO control ok before sscanf(\"\", \"%n\", &mut c_int)");
    // SAFETY: valid input and format C strings; the pointer is to a live
    // c_int, which is what C requires for %n.
    let r = unsafe {
        crate::stdio::sscanf(
            input.as_ptr() as *const c_char,
            fmt.as_ptr() as *const c_char,
            &mut four as *mut c_int,
        )
    };
    println!("REPRO control ok after r={} int={}", r, four);
}
