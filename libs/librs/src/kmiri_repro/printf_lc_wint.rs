use blueos_test_macro::test;
// printf's %lc arm (libs/librs/src/stdio/printf.rs:123-125) reads the
// variadic argument as c_longlong (8 bytes) although wint_t is a 4-byte
// unsigned int on this target (wchar_t = u32 in the BlueOS libc, and the
// platform C __WINT_TYPE__ is unsigned int).

// The claim's trigger: a conforming printf call with a wint_t argument.
#[test]
fn poc1_printf_lc() {
    semihosting::println!("REPRO trigger printf(\"%lc\", 0x41u32)");
    // SAFETY: the format string is NUL-terminated, `%lc` takes a wint_t and
    // 0x41u32 is a wint_t value, which is what the C standard requires.
    let r = unsafe {
        crate::stdio::printf(b"%lc\n\0".as_ptr() as *const libc::c_char, 0x41u32)
    };
    semihosting::println!("REPRO after printf r={}", r);
}

// Control: the same call with %c, which reads a c_int (4 bytes) and matches
// the 4-byte argument.
#[test]
fn control1_printf_c() {
    // SAFETY: the format string is NUL-terminated and `%c` takes an int,
    // which 0x41u32 is promoted to.
    let r = unsafe {
        crate::stdio::printf(b"%c\n\0".as_ptr() as *const libc::c_char, 0x41u32)
    };
    semihosting::println!("REPRO after printf %c r={}", r);
    semihosting::println!("REPRO control ok");
}
