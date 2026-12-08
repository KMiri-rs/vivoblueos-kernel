use blueos_test_macro::test;
// mq_receive() (libs/librs/src/mqueue/mod.rs:113-122) loads *msg_prio
// (an output parameter the caller has no reason to initialize) and passes the
// value to mq_timedsend. The load of the uninitialized c_uint is the claimed
// language-level UB.

fn repro_open(name: &[u8]) -> libc::c_int {
    // SAFETY: `name` is NUL-terminated and lives for the call; O_CREAT|O_RDWR
    // with mode 0600 and a NULL attr is the documented mq_open usage.
    unsafe {
        crate::mqueue::mq_open(
            name.as_ptr() as *const libc::c_char,
            libc::O_CREAT | libc::O_RDWR,
            0o600,
            core::ptr::null(),
        )
    }
}

// The claim's trigger: a real queue, a receive buffer, and an uninitialized
// (not just zeroed) priority slot.
#[test]
fn poc1_mq_receive_uninit_prio() {
    let fd = repro_open(b"/mqprio\0");
    semihosting::println!("REPRO evidence fd={}", fd);
    let mut buf = [0u8; 64];
    let mut prio = core::mem::MaybeUninit::<libc::c_uint>::uninit();
    semihosting::println!("REPRO trigger mq_receive(prio=uninit)");
    // SAFETY: `fd` is a message-queue descriptor from mq_open, `buf` is a
    // writable 64-byte object and `prio` points to a live c_uint. POSIX makes
    // msg_prio a pure output parameter, so it need not be initialized.
    let r = unsafe {
        crate::mqueue::mq_receive(
            fd,
            buf.as_mut_ptr() as *mut libc::c_char,
            buf.len(),
            prio.as_mut_ptr(),
        )
    };
    semihosting::println!("REPRO after mq_receive r={}", r);
    // SAFETY: mq_close takes the descriptor returned by mq_open.
    unsafe { crate::mqueue::mq_close(fd) };
}

// Control: mq_send on the same queue. Its priority is passed by value, so no
// uninitialized output slot is read.
#[test]
fn control1_mq_send_by_value_prio() {
    let fd = repro_open(b"/mqctl\0");
    let msg = b"hello\0";
    semihosting::println!("REPRO trigger control mq_send(prio=0)");
    // SAFETY: valid descriptor, a readable message and msg_len <= mq_msgsize.
    let r = unsafe {
        crate::mqueue::mq_send(
            fd,
            msg.as_ptr() as *const libc::c_char,
            msg.len(),
            0,
        )
    };
    semihosting::println!("REPRO after control r={}", r);
    semihosting::println!("REPRO control ok");
    // SAFETY: descriptor from mq_open.
    unsafe { crate::mqueue::mq_close(fd) };
}
