//! The game clock: heartbeat, rate changes, cycle boundaries, save stamps and time away.

use if_content::Content;
use if_core::time::{
    ClockCategory, ClockConfig, ClockKind, ClockVars, FakeClock, GameSpan, GameTime, Heartbeat,
    Rate, SaveStamps, Scheduler, Timestamp,
};

const HOUR_MS: u64 = 3_600_000;

fn cfg() -> ClockConfig {
    ClockVars::default().config()
}

#[test]
fn shipped_variables_give_ten_ticks_a_second_and_one_minute_cycles() {
    let vars = ClockVars::from_content(&Content::embedded().unwrap());
    assert_eq!(vars, ClockVars::default());
    let cfg = vars.config();
    assert_eq!(cfg.ticks_per_game_second, 10);
    assert_eq!(cfg.cycle, GameSpan(600));
    assert!(vars.offline_cap.is_none() && !vars.continue_last);
    assert!((vars.offline_efficiency - 1.0).abs() < f64::EPSILON);
    assert_eq!(vars.kinds.of(ClockCategory::DailyLimits), ClockKind::Real);
}

#[test]
fn game_time_follows_the_clock_at_the_save_ratio() {
    let mut clock = FakeClock::new(Timestamp(1_000));
    let mut beat = Heartbeat::new(GameTime(0), &clock);
    clock.advance(1_000);
    assert_eq!(beat.game_now(&cfg(), &clock), GameTime(10));
    clock.advance(99);
    assert_eq!(beat.game_now(&cfg(), &clock), GameTime(10), "floor");
}

#[test]
fn a_warp_changes_the_rate_without_losing_or_adding_ticks() {
    let mut clock = FakeClock::new(Timestamp(0));
    let mut beat = Heartbeat::new(GameTime(0), &clock);
    clock.advance(1_000);
    beat.set_rate(&cfg(), &clock, Rate(3_000));
    clock.advance(1_000);
    assert_eq!(beat.game_now(&cfg(), &clock), GameTime(40));
    beat.set_rate(&cfg(), &clock, Rate::NORMAL);
    clock.advance(1_000);
    assert_eq!(beat.game_now(&cfg(), &clock), GameTime(50));
}

#[test]
fn wall_at_is_never_early() {
    let clock = FakeClock::new(Timestamp(5_000));
    let beat = Heartbeat::new(GameTime(0), &clock);
    assert_eq!(beat.wall_at(&cfg(), GameTime(600)), Timestamp(65_000));
    // One tick is 100 ms; at triple speed 33.33 ms, rounded up.
    let mut fast = beat;
    fast.set_rate(&cfg(), &clock, Rate(3_000));
    assert_eq!(fast.wall_at(&cfg(), GameTime(1)), Timestamp(5_034));
}

#[test]
fn the_monotonic_reading_wins_over_a_changed_wall_clock() {
    let mut clock = FakeClock::new(Timestamp(100_000));
    let mut beat = Heartbeat::new(GameTime(0), &clock);
    clock.advance(2_000);
    clock.set_wall(Timestamp(0));
    assert_eq!(beat.game_now(&cfg(), &clock), GameTime(20));
}

#[test]
fn without_a_monotonic_reading_a_set_back_clock_stalls_nothing() {
    let mut clock = FakeClock::new(Timestamp(100_000));
    clock.monotonic = None;
    let mut beat = Heartbeat::new(GameTime(0), &clock);
    clock.advance(2_000);
    assert_eq!(beat.game_now(&cfg(), &clock), GameTime(20));
    clock.set_wall(Timestamp(50_000));
    assert_eq!(
        beat.game_now(&cfg(), &clock),
        GameTime(20),
        "never backwards"
    );
    clock.advance(1_000);
    assert_eq!(
        beat.game_now(&cfg(), &clock),
        GameTime(30),
        "runs on from here"
    );
}

#[test]
fn resume_pays_the_time_away() {
    let clock = FakeClock::new(Timestamp(36_000_000 + 500));
    let stamps = SaveStamps::new(Timestamp(500));
    let (mut beat, away) = Heartbeat::resume(&cfg(), &clock, GameTime(70), stamps);
    assert_eq!(away.millis, 10 * HOUR_MS);
    assert_eq!(away.behind_millis, 0);
    assert_eq!(beat.game_now(&cfg(), &clock), GameTime(70 + 360_000));
}

#[test]
fn a_clock_set_back_gives_no_time_away_and_says_so() {
    let clock = FakeClock::new(Timestamp(1_000));
    let stamps = SaveStamps::new(Timestamp(5_000));
    let (mut beat, away) = Heartbeat::resume(&cfg(), &clock, GameTime(70), stamps);
    assert_eq!(away.millis, 0);
    assert!(away.behind_millis > 0);
    assert_eq!(beat.game_now(&cfg(), &clock), GameTime(70));
}

#[test]
fn stamping_keeps_the_previous_save() {
    let mut stamps = SaveStamps::new(Timestamp(1));
    stamps.stamp(Timestamp(9));
    assert_eq!(
        (stamps.previous, stamps.current),
        (Timestamp(1), Timestamp(9))
    );
}

#[test]
fn work_runs_at_the_cycle_boundary_never_before_in_due_order() {
    let cfg = cfg();
    let mut s = Scheduler::new();
    s.push(GameTime(700), "late");
    s.push(GameTime(1), "first");
    s.push(GameTime(600), "second");
    s.push(GameTime(600), "third");
    assert_eq!(s.next_boundary(&cfg), Some(GameTime(600)));
    assert_eq!(s.pop_due(&cfg, GameTime(599)), None);
    let mut run = Vec::new();
    while let Some(work) = s.pop_due(&cfg, GameTime(600)) {
        run.push(work);
    }
    assert_eq!(
        run,
        [
            (GameTime(1), "first"),
            (GameTime(600), "second"),
            (GameTime(600), "third")
        ]
    );
    assert_eq!(
        s.next_boundary(&cfg),
        Some(GameTime(1_200)),
        "jumps to the next cycle with work"
    );
}

#[test]
fn work_due_at_tick_zero_is_due_at_once() {
    let mut s = Scheduler::new();
    s.push(GameTime(0), ());
    assert_eq!(s.pop_due(&cfg(), GameTime(0)), Some((GameTime(0), ())));
}
