// Tty::ioctl(TCGETS) (n_tty.rs:328-333) calls store_user_termios, which
// does `*ptr = *termios` with a 36-byte kernel Termios (n_tty.rs:117-123).
// libc::termios is 52 bytes (NCCS = 32, newlib/mod.rs:196-208), so bytes
// 36..52 stay as the caller left them. TCGETS is an output ioctl, so a caller
// that leaves the struct uninitialized and then reads c_cc[19] (offset 36)
// reads an uninitialized integer.
extern crate alloc;
use blueos_test_macro::test;
use core::mem::MaybeUninit;
use crate::devices::Device;

#[test]
fn poc1_tcgets_then_read_c_cc_tail() {
    let dev = crate::devices::console::get_console();
    semihosting::println!(
        "REPRO evidence termios_size={} nccs={} kernel_termios_size={}",
        core::mem::size_of::<libc::termios>(),
        libc::NCCS,
        core::mem::size_of::<crate::devices::tty::termios::Termios>()
    );
    let mut t: MaybeUninit<libc::termios> = MaybeUninit::uninit();
    let arg = t.as_mut_ptr() as usize;
    semihosting::println!("REPRO trigger");
    let r = dev.ioctl(libc::TCGETS as u32, arg);
    semihosting::println!("REPRO evidence ioctl={:?}", r);
    // SAFETY: TCGETS is an output ioctl and the call returned Ok, so the
    // kernel has stored its Termios through the pointer above.
    let t = unsafe { t.assume_init() };
    let b = t.c_cc[19];
    semihosting::println!("REPRO after c_cc19={}", b);
}

// Control: zero the whole struct first, so every byte read was stored.
#[test]
fn control1_tcgets_zeroed_termios() {
    let dev = crate::devices::console::get_console();
    // SAFETY: libc::termios is plain integer fields; all-zero is a valid value
    // for it, and this is the control's "initialized buffer" precondition.
    let mut t: libc::termios = unsafe { core::mem::zeroed() };
    semihosting::println!("REPRO control trigger");
    let r = dev.ioctl(libc::TCGETS as u32, &mut t as *mut libc::termios as usize);
    semihosting::println!(
        "REPRO control ok ioctl={:?} c_cc19={}",
        r,
        t.c_cc[19]
    );
}
