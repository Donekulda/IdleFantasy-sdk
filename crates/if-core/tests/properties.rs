//! Phase 2 property tests: XP and levels, prestige points and tower scaling.

use if_content::Content;
use if_core::modifiers::{
    Modifier, ModifierContext, ModifierKind, ModifierScope, ModifierSource, ModifierStack, Op,
    Origin, Provenance,
};
use if_core::sim::tower::{hp_scaling_mult, scaling_progress, stat_scaling_mult};
use if_core::skills::prestige::{award_points, points_for_xp};
use if_core::skills::xp::{
    Level, MAX_LEVEL, level_for_xp, next_level_threshold, progress_fraction, xp_for_level,
    xp_to_next_level,
};
use proptest::prelude::*;

proptest! {
    #[test]
    fn level_for_xp_inverts_xp_for_level(n in 1u32..=u32::from(MAX_LEVEL)) {
        let level = Level::new(n);
        prop_assert_eq!(level_for_xp(xp_for_level(level)), level);
    }

    #[test]
    fn a_level_is_reached_exactly_at_its_threshold(n in 2u32..=u32::from(MAX_LEVEL)) {
        let at = xp_for_level(Level::new(n));
        prop_assert_eq!(u32::from(level_for_xp(at).get()), n);
        prop_assert_eq!(u32::from(level_for_xp(at - 1).get()), n - 1);
    }

    #[test]
    fn level_is_monotonic_in_xp(a in any::<u64>(), b in any::<u64>()) {
        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
        prop_assert!(level_for_xp(lo) <= level_for_xp(hi));
    }

    #[test]
    fn xp_helpers_never_overflow_or_panic(xp in any::<u64>()) {
        let level = level_for_xp(xp);
        prop_assert!(level >= Level::MIN && level <= Level::MAX);
        let to_next = xp_to_next_level(xp);
        let next = next_level_threshold(xp);
        let progress = progress_fraction(xp);
        prop_assert!((0.0..=1.0).contains(&progress));
        if level == Level::MAX {
            prop_assert_eq!(to_next, 0);
        } else {
            prop_assert!(to_next > 0);
            prop_assert_eq!(next, xp + to_next);
        }
    }

    #[test]
    fn prestige_points_do_not_decrease_with_xp(a in any::<u64>(), b in any::<u64>()) {
        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
        prop_assert!(points_for_xp(lo) <= points_for_xp(hi));
    }

    #[test]
    fn award_points_respects_a_nonzero_cap(earned in any::<u32>(), xp in any::<u64>(), cap in 1u32..) {
        prop_assert!(award_points(earned, xp, cap) <= cap);
    }

    #[test]
    fn tower_scaling_is_monotonic_and_bounded(a in 0u32..100_000, b in 0u32..100_000) {
        let c = Content::embedded().unwrap();
        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
        prop_assert!(scaling_progress(&c.tower, lo) <= scaling_progress(&c.tower, hi));
        prop_assert!((0.0..=1.0).contains(&scaling_progress(&c.tower, hi)));
        prop_assert!(hp_scaling_mult(&c.tower, lo) <= hp_scaling_mult(&c.tower, hi));
        prop_assert!(stat_scaling_mult(&c.tower, lo) <= stat_scaling_mult(&c.tower, hi));
        prop_assert!(hp_scaling_mult(&c.tower, lo) >= 1.0);
    }
}

fn term_strategy() -> impl Strategy<Value = Modifier> {
    let source = prop_oneof![
        Just(ModifierSource::Boost2x),
        Just(ModifierSource::PostPrestigeBoost),
        Just(ModifierSource::Blessing),
        Just(ModifierSource::Prestige),
        Just(ModifierSource::Gear),
    ];
    let op = prop_oneof![
        (-2.0f64..2.0).prop_map(Op::Add),
        (0.1f64..3.0).prop_map(Op::Mul),
    ];
    (source, op, any::<bool>(), any::<bool>()).prop_map(|(source, op, purchased, isle)| Modifier {
        kind: ModifierKind::Xp,
        source,
        scope: ModifierScope::Global,
        op,
        origin: if purchased {
            Origin::Purchased
        } else {
            Origin::Earned
        },
        on_elder_isle: isle,
        provenance: Provenance::None,
    })
}

fn stack_of(terms: &[Modifier]) -> ModifierStack {
    let mut stack = ModifierStack::new();
    for t in terms {
        stack.push(t.clone());
    }
    stack
}

proptest! {
    /// The result and its trace do not depend on the order terms were pushed in, and the kind's floor holds.
    #[test]
    fn stack_resolve_ignores_push_order_and_keeps_the_floor(
        terms in proptest::collection::vec(term_strategy(), 0..12).prop_flat_map(|v| {
            let shuffled = Just(v.clone()).prop_shuffle();
            (Just(v), shuffled)
        }),
        ironman in any::<bool>(),
        isle in any::<bool>(),
    ) {
        let (original, shuffled) = terms;
        let ctx = ModifierContext { ironman, on_elder_isle: isle };
        let scope = ModifierScope::Global;
        let a = stack_of(&original).resolve(ModifierKind::Xp, &scope, None, &ctx);
        let b = stack_of(&shuffled).resolve(ModifierKind::Xp, &scope, None, &ctx);
        prop_assert_eq!(&a, &b);
        prop_assert!(a.value >= 0.0);
    }
}
