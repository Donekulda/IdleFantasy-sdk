//! The integrity verdict and the backward-clock signal.

use if_core::integrity::{Signal, Verdict, clock_signal};
use if_core::time::{SaveStamps, Timestamp};

#[test]
fn only_a_verified_save_keeps_ironman() {
    assert!(Verdict::Verified.keeps_ironman());
    assert!(!Verdict::Unverified.keeps_ironman());
    assert!(!Verdict::Tampered.keeps_ironman());
}

#[test]
fn a_clock_earlier_than_the_last_save_is_a_signal() {
    let stamps = SaveStamps::new(Timestamp(5_000));
    assert_eq!(
        clock_signal(stamps.time_away(Timestamp(4_999))),
        Some(Signal::ClockWentBack)
    );
    assert_eq!(clock_signal(stamps.time_away(Timestamp(5_000))), None);
}
