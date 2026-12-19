//! The Phase 3 gate: invariants of the state, the clock and the random streams, and requirement checks against the
//! shipped content.

mod common;

use if_content::{Content, ItemId, RequirementState, SKILLS, SkillId};
use if_core::rng::{Domain, Rng, SeededRng};
use if_core::state::{GameState, LoadoutSlot, StateError};
use if_core::time::{ClockVars, FakeClock, GameTime, Heartbeat, Rate, Timestamp};
use proptest::prelude::*;
use std::sync::LazyLock;

static CONTENT: LazyLock<Content> = LazyLock::new(common::android_base);

const ITEMS: [&str; 4] = [
    "iron_ore",
    "bronze_sword",
    "bronze_2h_sword",
    "bronze_kiteshield",
];

#[derive(Debug, Clone)]
enum Op {
    Add(usize, u32),
    Remove(usize, u32),
    Equip(LoadoutSlot, usize),
    Unequip(LoadoutSlot),
}

fn op() -> impl Strategy<Value = Op> {
    let item = 0..ITEMS.len();
    let slot = prop::sample::select(vec![
        LoadoutSlot::WeaponAttack,
        LoadoutSlot::WeaponStrength,
        LoadoutSlot::Shield,
        LoadoutSlot::Head,
    ]);
    prop_oneof![
        (item.clone(), 0_u32..5).prop_map(|(i, n)| Op::Add(i, n)),
        (item.clone(), 0_u32..5).prop_map(|(i, n)| Op::Remove(i, n)),
        (slot.clone(), item).prop_map(|(s, i)| Op::Equip(s, i)),
        slot.prop_map(Op::Unequip),
    ]
}

fn apply(s: &mut GameState, op: &Op) -> Result<(), StateError> {
    match *op {
        Op::Add(i, n) => s.add_item(&CONTENT, &ItemId::from(ITEMS[i]), n).map(|_| ()),
        Op::Remove(i, n) => s
            .remove_item(&CONTENT, &ItemId::from(ITEMS[i]), n)
            .map(|_| ()),
        Op::Equip(slot, i) => s.equip(&CONTENT, slot, &ItemId::from(ITEMS[i])).map(|_| ()),
        Op::Unequip(slot) => {
            s.unequip(slot);
            Ok(())
        }
    }
}

proptest! {
    #[test]
    fn counts_follow_a_model_never_go_negative_and_refusals_change_nothing(ops in prop::collection::vec(op(), 0..60)) {
        let mut s = GameState::new(1, Timestamp(0));
        let mut model = [0_u32; ITEMS.len()];
        for op in &ops {
            let before = s.clone();
            let result = apply(&mut s, op);
            match (op, &result) {
                (Op::Add(i, n), Ok(())) => model[*i] += n,
                (Op::Remove(i, n), Ok(())) => model[*i] -= n,
                (Op::Remove(i, n), Err(_)) => prop_assert!(*n > model[*i]),
                (_, Err(_)) => prop_assert_eq!(&s, &before),
                _ => {}
            }
            for (i, item) in ITEMS.iter().enumerate() {
                prop_assert_eq!(s.inventory().count(item), model[i]);
            }
            for (_, worn) in s.equipment().iter() {
                prop_assert!(s.inventory().count(worn.as_str()) > 0, "worn items are owned");
            }
        }
    }

    #[test]
    fn equip_then_unequip_is_lossless(owned in 0..ITEMS.len(), xp in 0_u64..1_000_000) {
        let mut s = GameState::new(1, Timestamp(0));
        s.grant_xp(&SkillId::from("attack"), xp).unwrap();
        let item = ItemId::from(ITEMS[owned]);
        s.add_item(&CONTENT, &item, 1).unwrap();
        for slot in LoadoutSlot::ALL {
            let before = s.clone();
            if s.equip(&CONTENT, slot, &item).is_ok() {
                prop_assert_eq!(s.unequip(slot), Some(item.clone()));
                prop_assert_eq!(&s, &before);
            }
        }
    }

    #[test]
    fn clones_are_independent(ops in prop::collection::vec(op(), 0..20)) {
        let original = GameState::new(1, Timestamp(0));
        let mut copy = original.clone();
        copy.earn_coins(1);
        for op in &ops {
            let _ = apply(&mut copy, op);
        }
        prop_assert_eq!(original, GameState::new(1, Timestamp(0)));
    }

    #[test]
    fn game_time_never_goes_back(
        steps in prop::collection::vec((0_u64..10_000, -100_000_i64..100_000, 0_u32..5_000), 1..40),
        monotonic: bool,
    ) {
        let cfg = ClockVars::default().config();
        let mut clock = FakeClock::new(Timestamp(1_000_000));
        if !monotonic {
            clock.monotonic = None;
        }
        let mut beat = Heartbeat::new(GameTime(0), &clock);
        let mut last = GameTime(0);
        for (pass, jump, rate) in steps {
            clock.advance(pass);
            clock.set_wall(Timestamp(clock.wall.0 + jump));
            let now = beat.game_now(&cfg, &clock);
            prop_assert!(now >= last);
            beat.set_rate(&cfg, &clock, Rate(rate));
            last = now;
        }
    }

    #[test]
    fn a_seed_gives_one_stream_and_forks_differ(seed: u64, counter in 0_u64..1_000) {
        let draw = |mut rng: SeededRng| (0..3).map(|_| rng.next_u64()).collect::<Vec<_>>();
        let a = draw(SeededRng::fork(seed, Domain::Session, counter));
        prop_assert_eq!(&a, &draw(SeededRng::fork(seed, Domain::Session, counter)));
        prop_assert_ne!(&a, &draw(SeededRng::fork(seed, Domain::Session, counter + 1)));
        prop_assert_ne!(&a, &draw(SeededRng::fork(seed, Domain::Inn, counter)));
    }
}

#[test]
fn every_equipment_requirement_follows_the_skill_levels() {
    let fresh = GameState::new(1, Timestamp(0));
    let mut master = fresh.clone();
    for skill in SKILLS {
        master.grant_xp(&SkillId::from(*skill), u64::MAX).unwrap();
    }
    let mut gated = 0;
    for (id, item) in &CONTENT.equipment {
        let needs_more_than_one = item.requirements.values().any(|&level| level > 1);
        assert_eq!(item.requires.evaluate(&fresh), !needs_more_than_one, "{id}");
        assert!(item.requires.evaluate(&master), "{id}");
        gated += usize::from(needs_more_than_one);
    }
    assert!(gated > 0);
    assert_eq!(master.skill_level(&SkillId::from("mining")), 99);
}
