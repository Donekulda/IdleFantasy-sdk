//! The integrity verdict and the backward-clock signal.

use if_core::integrity::{AntiCheat, Signal, Verdict, clock_signal};
use if_core::time::{SaveStamps, Timestamp};

#[test]
fn only_a_verified_save_keeps_ironman() {
    assert!(Verdict::Verified.keeps_ironman());
    assert!(!Verdict::Unverified.keeps_ironman());
    assert!(!Verdict::Tampered.keeps_ironman());
}

fn checks(tolerance: u32) -> AntiCheat {
    AntiCheat {
        clock_tolerance_seconds: tolerance,
        ..AntiCheat::default()
    }
}

#[test]
fn a_clock_earlier_than_the_last_save_is_a_signal() {
    let stamps = SaveStamps::new(Timestamp(5_000));
    assert_eq!(
        clock_signal(stamps.time_away(Timestamp(4_999)), &checks(0)),
        Some(Signal::ClockWentBack)
    );
    assert_eq!(
        clock_signal(stamps.time_away(Timestamp(5_000)), &checks(0)),
        None
    );
}

#[test]
fn a_small_step_back_is_tolerated() {
    let stamps = SaveStamps::new(Timestamp(500_000));
    let away = |behind: i64| stamps.time_away(Timestamp(500_000 - behind));
    assert_eq!(clock_signal(away(120_000), &AntiCheat::default()), None);
    assert!(clock_signal(away(120_001), &AntiCheat::default()).is_some());
}

#[test]
fn either_switch_turns_the_clock_check_off() {
    let away = SaveStamps::new(Timestamp(500_000)).time_away(Timestamp(0));
    for off in [
        AntiCheat {
            enabled: false,
            ..AntiCheat::default()
        },
        AntiCheat {
            clock_trust: false,
            ..AntiCheat::default()
        },
    ] {
        assert_eq!(clock_signal(away, &off), None);
    }
}

#[test]
fn the_shipped_checks_are_on() {
    let c = if_content::Content::embedded().unwrap();
    assert_eq!(AntiCheat::from_content(&c), AntiCheat::default());
}
