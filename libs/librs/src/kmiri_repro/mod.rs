//! Tests that reproduce undefined behavior reported upstream; run one with
//! BLUEOS_MIRI_TEST_FILTER="--exact kmiri_repro::<module>::<test>" (see KMiri-rs blueos/README.md).
mod fcntl_int_arg;
mod gai_strerror_dangling;
mod mq_receive_prio;
mod printf_lc_wint;
mod printf_precision_overread;
mod pthread_rwlock_initializer_size;
mod scandir_empty_free;
mod scanf_hhn;
mod signal_old_action_uninit;
mod sigwait_info_uninit;
mod stdio_init_race;
mod strerror_r_race;
mod waitval_post_race;
