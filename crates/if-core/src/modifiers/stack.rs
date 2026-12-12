//! The modifier stack: terms from every source and the one function that composes them.

use std::cmp::Ordering;

use if_content::{CombatStat, EquipmentSetId, ItemId, ModifierKind, SkillId};

use super::kind::kind_spec;

/// Where a term comes from. The rank is the order of application and of the trace, never insertion order.
/// Phase 1 fixes only what Android fixes (boost, blessing, prestige) plus gear; every other source gets a rank,
/// with gaps left in the numbers, when it is wired.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ModifierSource {
    Boost2x,
    PostPrestigeBoost,
    Blessing,
    /// The Golden Goose pet's coin bonus. Rank 35 is provisional until the pets proposal.
    Pet,
    Prestige,
    Gear,
    /// A sphere's own modifiers. Rank provisional.
    Sphere,
    /// An effect without a class of its own. Rank provisional.
    Effect,
}

impl ModifierSource {
    pub const fn rank(self) -> u16 {
        match self {
            Self::Boost2x => 10,
            Self::PostPrestigeBoost => 20,
            Self::Blessing => 30,
            Self::Pet => 35,
            Self::Prestige => 40,
            Self::Gear => 50,
            Self::Sphere => 60,
            Self::Effect => 70,
        }
    }
}

/// One term. `Add` is in the kind's stack unit (a fraction for percent kinds, so +5 percentage points is
/// `Add(0.05)`); `Mul` is an independent factor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Op {
    Add(f64),
    Mul(f64),
}

impl Op {
    fn tag(self) -> u8 {
        match self {
            Op::Add(_) => 0,
            Op::Mul(_) => 1,
        }
    }

    fn value(self) -> f64 {
        match self {
            Op::Add(v) | Op::Mul(v) => v,
        }
    }
}

/// Purchased terms are inert for ironmen; earned ones always apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Origin {
    Earned,
    Purchased,
}

/// What a term applies to, and what a resolve asks for. A global term applies to every query; a skill or stat
/// term only to the query for that skill or stat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModifierScope {
    Global,
    Skill(SkillId),
    Stat(CombatStat),
}

/// Where a term came from, for the trace. The order (none, then items, then sets by key and threshold) is the tie
/// break inside one source.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Provenance {
    None,
    Item(ItemId),
    SetBonus {
        set: EquipmentSetId,
        pieces: u32,
    },
    /// The sphere or effect with this id.
    Entry(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Modifier {
    pub kind: ModifierKind,
    pub source: ModifierSource,
    pub scope: ModifierScope,
    pub op: Op,
    pub origin: Origin,
    /// `false`: ignored while the player is on the Elder Isle.
    pub on_elder_isle: bool,
    pub provenance: Provenance,
}

/// The player state a resolve needs: nothing but two flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ModifierContext {
    pub ironman: bool,
    pub on_elder_isle: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClampSide {
    Min,
    Max,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkipReason {
    Ironman,
    ElderIsle,
    OtherScope,
    /// The policy of the active set denies the term.
    Denied,
}

/// One term as it went through the composition.
#[derive(Debug, Clone, PartialEq)]
pub struct TraceStep {
    pub source: ModifierSource,
    pub op: Op,
    /// The running value after this step (unchanged for a skipped term).
    pub value_after: f64,
    pub provenance: Provenance,
    pub skipped: Option<SkipReason>,
    /// The last applied step carries this when the final clamp changed the result.
    pub clamped_here: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Resolved {
    pub value: f64,
    pub clamped: Option<ClampSide>,
    /// Add terms in rank order, then mul terms in rank order.
    pub trace: Vec<TraceStep>,
}

/// Terms kept in a fixed order, independent of the order they were pushed in.
#[derive(Debug, Clone, Default)]
pub struct ModifierStack {
    terms: Vec<Modifier>,
}

fn order(a: &Modifier, b: &Modifier) -> Ordering {
    a.kind
        .cmp(&b.kind)
        .then(a.source.rank().cmp(&b.source.rank()))
        .then_with(|| a.provenance.cmp(&b.provenance))
        .then(a.op.tag().cmp(&b.op.tag()))
        .then_with(|| a.op.value().total_cmp(&b.op.value()))
}

/// Rounds to 9 decimals so that `x0.8` and `x1.25` cancel to exactly `1.0`.
fn round9(v: f64) -> f64 {
    (v * 1e9).round() / 1e9
}

impl ModifierStack {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.terms.len()
    }

    pub fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }

    /// Inserts at the position given by (kind, source rank, provenance, op, value), so two stacks holding the same
    /// terms are identical whatever order they were built in.
    pub fn push(&mut self, m: Modifier) {
        let at = self
            .terms
            .partition_point(|t| order(t, &m) != Ordering::Greater);
        self.terms.insert(at, m);
    }

    /// Composes `kind` for `scope`:
    ///
    /// 1. terms of other scopes, purchased terms of an ironman and terms ignored on the Elder Isle are skipped;
    /// 2. `value = base + sum of the Add terms` (rank order);
    /// 3. `value *= each Mul term`, in sequence (`Mul(2)` and `Mul(2)` give x4);
    /// 4. rounded to 9 decimals;
    /// 5. clamped to the kind's bounds, recording the side.
    ///
    /// `base` overrides the kind's starting value. Rounding to a consumer's unit is the caller's job.
    pub fn resolve(
        &self,
        kind: ModifierKind,
        scope: &ModifierScope,
        base: Option<f64>,
        ctx: &ModifierContext,
    ) -> Resolved {
        self.resolve_with(kind, scope, base, ctx, |_| false)
    }

    /// [`resolve`](Self::resolve), also skipping the terms `denied` names (the policy of the active set).
    pub fn resolve_with(
        &self,
        kind: ModifierKind,
        scope: &ModifierScope,
        base: Option<f64>,
        ctx: &ModifierContext,
        denied: impl Fn(&Modifier) -> bool,
    ) -> Resolved {
        let spec = kind_spec(kind);
        let skip_reason = |m: &Modifier| {
            if m.scope != ModifierScope::Global && m.scope != *scope {
                Some(SkipReason::OtherScope)
            } else if ctx.ironman && m.origin == Origin::Purchased {
                Some(SkipReason::Ironman)
            } else if ctx.on_elder_isle && !m.on_elder_isle {
                Some(SkipReason::ElderIsle)
            } else if denied(m) {
                Some(SkipReason::Denied)
            } else {
                None
            }
        };
        let of_kind = || self.terms.iter().filter(|m| m.kind == kind);
        let mut value = base.unwrap_or(spec.base);
        let mut trace = Vec::new();
        for want_add in [true, false] {
            for m in of_kind().filter(|m| matches!(m.op, Op::Add(_)) == want_add) {
                let skipped = skip_reason(m);
                if skipped.is_none() {
                    value = match m.op {
                        Op::Add(v) => value + v,
                        Op::Mul(v) => value * v,
                    };
                }
                trace.push(TraceStep {
                    source: m.source,
                    op: m.op,
                    value_after: value,
                    provenance: m.provenance.clone(),
                    skipped,
                    clamped_here: false,
                });
            }
        }
        value = round9(value);
        let mut clamped = None;
        if let Some(min) = spec.min
            && value < min
        {
            value = min;
            clamped = Some(ClampSide::Min);
        } else if let Some(max) = spec.max
            && value > max
        {
            value = max;
            clamped = Some(ClampSide::Max);
        }
        if clamped.is_some()
            && let Some(last) = trace.iter_mut().rev().find(|s| s.skipped.is_none())
        {
            last.clamped_here = true;
        }
        Resolved {
            value,
            clamped,
            trace,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CTX: ModifierContext = ModifierContext {
        ironman: false,
        on_elder_isle: false,
    };

    fn term(kind: ModifierKind, source: ModifierSource, op: Op) -> Modifier {
        Modifier {
            kind,
            source,
            scope: ModifierScope::Global,
            op,
            origin: Origin::Earned,
            on_elder_isle: true,
            provenance: Provenance::None,
        }
    }

    fn xp(source: ModifierSource, op: Op) -> Modifier {
        term(ModifierKind::Xp, source, op)
    }

    fn stack(terms: impl IntoIterator<Item = Modifier>) -> ModifierStack {
        let mut s = ModifierStack::new();
        for t in terms {
            s.push(t);
        }
        s
    }

    fn resolve_xp(s: &ModifierStack) -> Resolved {
        s.resolve(ModifierKind::Xp, &ModifierScope::Global, None, &CTX)
    }

    #[test]
    fn an_empty_stack_returns_the_kind_base() {
        let r = resolve_xp(&ModifierStack::new());
        assert_eq!((r.value, r.clamped), (1.0, None));
        assert!(r.trace.is_empty());
        let r = ModifierStack::new().resolve(
            ModifierKind::DeathKeep,
            &ModifierScope::Global,
            None,
            &CTX,
        );
        assert_eq!(r.value, 0.10);
    }

    #[test]
    fn add_terms_sum_and_mul_terms_multiply_in_sequence() {
        let s = stack([
            xp(ModifierSource::Prestige, Op::Add(0.25)),
            xp(ModifierSource::Gear, Op::Add(0.5)),
        ]);
        assert_eq!(resolve_xp(&s).value, 1.75);
        let s = stack([
            xp(ModifierSource::Prestige, Op::Mul(2.0)),
            xp(ModifierSource::Gear, Op::Mul(2.0)),
        ]);
        assert_eq!(resolve_xp(&s).value, 4.0);
    }

    #[test]
    fn adds_apply_before_muls_whatever_the_source() {
        // (1 + 0.5) * 2 = 3, not 1 * 2 + 0.5.
        let s = stack([
            xp(ModifierSource::Boost2x, Op::Mul(2.0)),
            xp(ModifierSource::Gear, Op::Add(0.5)),
        ]);
        assert_eq!(resolve_xp(&s).value, 3.0);
    }

    #[test]
    fn the_android_xp_example_gives_3_75() {
        // XP x3.75 = 2 x 1.5 x 1.25 (boost, blessing, prestige).
        let s = stack([
            xp(ModifierSource::Prestige, Op::Mul(1.25)),
            xp(ModifierSource::Boost2x, Op::Mul(2.0)),
            xp(ModifierSource::Blessing, Op::Mul(1.5)),
        ]);
        let r = resolve_xp(&s);
        assert_eq!(r.value, 3.75);
        let sources: Vec<_> = r.trace.iter().map(|t| t.source).collect();
        assert_eq!(
            sources,
            [
                ModifierSource::Boost2x,
                ModifierSource::Blessing,
                ModifierSource::Prestige
            ]
        );
        let after: Vec<_> = r.trace.iter().map(|t| t.value_after).collect();
        assert_eq!(after, [2.0, 3.0, 3.75]);
    }

    #[test]
    fn a_penalty_and_its_cancelling_bonus_return_exactly_to_one() {
        let s = stack([
            term(ModifierKind::Xp, ModifierSource::Gear, Op::Mul(0.8)),
            term(ModifierKind::Xp, ModifierSource::Gear, Op::Mul(1.25)),
        ]);
        assert_eq!(resolve_xp(&s).value, 1.0);
        let s = stack([
            xp(ModifierSource::Gear, Op::Add(-0.1)),
            xp(ModifierSource::Gear, Op::Add(0.1)),
        ]);
        assert_eq!(resolve_xp(&s).value, 1.0);
    }

    #[test]
    fn a_penalty_can_flip_into_a_bonus() {
        let s = stack([
            xp(ModifierSource::Gear, Op::Add(-0.2)),
            xp(ModifierSource::Gear, Op::Add(0.5)),
        ]);
        assert_eq!(resolve_xp(&s).value, 1.3);
    }

    #[test]
    fn floors_and_caps_clamp_and_mark_the_last_applied_step() {
        let s = stack([xp(ModifierSource::Gear, Op::Add(-2.0))]);
        let r = resolve_xp(&s);
        assert_eq!((r.value, r.clamped), (0.0, Some(ClampSide::Min)));
        assert!(r.trace[0].clamped_here);
        assert_eq!(r.trace[0].value_after, -1.0);

        let speed = term(
            ModifierKind::ToolEfficiency,
            ModifierSource::Gear,
            Op::Mul(0.01),
        );
        let r = stack([speed]).resolve(
            ModifierKind::ToolEfficiency,
            &ModifierScope::Global,
            None,
            &CTX,
        );
        assert_eq!((r.value, r.clamped), (0.1, Some(ClampSide::Min)));

        let keep = term(
            ModifierKind::DeathKeep,
            ModifierSource::Prestige,
            Op::Add(0.8),
        );
        let r = stack([keep]).resolve(ModifierKind::DeathKeep, &ModifierScope::Global, None, &CTX);
        assert_eq!((r.value, r.clamped), (0.60, Some(ClampSide::Max)));

        let cost = term(
            ModifierKind::BlessingCost,
            ModifierSource::Prestige,
            Op::Add(-0.9),
        );
        let r = stack([cost]).resolve(
            ModifierKind::BlessingCost,
            &ModifierScope::Global,
            None,
            &CTX,
        );
        assert_eq!((r.value, r.clamped), (0.5, Some(ClampSide::Min)));
    }

    #[test]
    fn an_unclamped_result_marks_nothing() {
        let r = resolve_xp(&stack([xp(ModifierSource::Gear, Op::Add(0.1))]));
        assert_eq!(r.clamped, None);
        assert!(r.trace.iter().all(|s| !s.clamped_here));
    }

    #[test]
    fn the_result_does_not_depend_on_insertion_order() {
        let terms = vec![
            xp(ModifierSource::Prestige, Op::Mul(1.1)),
            xp(ModifierSource::Gear, Op::Mul(1.3)),
            xp(ModifierSource::Gear, Op::Add(0.07)),
            xp(ModifierSource::Prestige, Op::Add(0.11)),
            xp(ModifierSource::Boost2x, Op::Mul(2.0)),
            Modifier {
                provenance: Provenance::Item("ring".into()),
                ..xp(ModifierSource::Gear, Op::Mul(1.7))
            },
            Modifier {
                provenance: Provenance::SetBonus {
                    set: "vanguard".into(),
                    pieces: 2,
                },
                ..xp(ModifierSource::Gear, Op::Mul(1.2))
            },
        ];
        let reference = resolve_xp(&stack(terms.clone()));
        let mut rotated = terms.clone();
        for _ in 0..terms.len() {
            rotated.rotate_left(1);
            assert_eq!(resolve_xp(&stack(rotated.clone())), reference);
        }
        let mut reversed = terms;
        reversed.reverse();
        assert_eq!(resolve_xp(&stack(reversed)), reference);
    }

    #[test]
    fn within_gear_items_come_before_sets() {
        let item = Modifier {
            provenance: Provenance::Item("ring".into()),
            ..xp(ModifierSource::Gear, Op::Add(0.1))
        };
        let set = Modifier {
            provenance: Provenance::SetBonus {
                set: "a_set".into(),
                pieces: 3,
            },
            ..xp(ModifierSource::Gear, Op::Add(0.2))
        };
        let plain = xp(ModifierSource::Gear, Op::Add(0.3));
        let r = resolve_xp(&stack([set, item, plain]));
        let provenances: Vec<_> = r.trace.iter().map(|t| t.provenance.clone()).collect();
        assert_eq!(provenances[0], Provenance::None);
        assert_eq!(provenances[1], Provenance::Item("ring".into()));
        assert!(matches!(provenances[2], Provenance::SetBonus { .. }));
    }

    #[test]
    fn terms_of_other_scopes_are_skipped_but_traced() {
        let mining = Modifier {
            scope: ModifierScope::Skill("mining".into()),
            ..xp(ModifierSource::Gear, Op::Add(0.5))
        };
        let global = xp(ModifierSource::Gear, Op::Add(0.1));
        let s = stack([mining, global]);
        let fishing = ModifierScope::Skill("fishing".into());
        let r = s.resolve(ModifierKind::Xp, &fishing, None, &CTX);
        assert_eq!(r.value, 1.1);
        assert_eq!(r.trace.len(), 2);
        assert_eq!(
            r.trace
                .iter()
                .filter(|t| t.skipped == Some(SkipReason::OtherScope))
                .count(),
            1
        );
        let mining = ModifierScope::Skill("mining".into());
        assert_eq!(s.resolve(ModifierKind::Xp, &mining, None, &CTX).value, 1.6);
        // A global query only sees global terms.
        assert_eq!(resolve_xp(&s).value, 1.1);
    }

    #[test]
    fn purchased_terms_are_inert_for_an_ironman() {
        let bought = Modifier {
            origin: Origin::Purchased,
            ..xp(ModifierSource::Boost2x, Op::Mul(2.0))
        };
        let earned = xp(ModifierSource::Prestige, Op::Mul(1.5));
        let s = stack([bought, earned]);
        let ironman = ModifierContext {
            ironman: true,
            on_elder_isle: false,
        };
        let r = s.resolve(ModifierKind::Xp, &ModifierScope::Global, None, &ironman);
        assert_eq!(r.value, 1.5);
        assert_eq!(r.trace[0].skipped, Some(SkipReason::Ironman));
        assert_eq!(resolve_xp(&s).value, 3.0);
    }

    #[test]
    fn terms_can_be_ignored_on_the_elder_isle() {
        let off_isle = Modifier {
            on_elder_isle: false,
            ..xp(ModifierSource::Gear, Op::Add(0.5))
        };
        let s = stack([off_isle]);
        let isle = ModifierContext {
            ironman: false,
            on_elder_isle: true,
        };
        let r = s.resolve(ModifierKind::Xp, &ModifierScope::Global, None, &isle);
        assert_eq!(r.value, 1.0);
        assert_eq!(r.trace[0].skipped, Some(SkipReason::ElderIsle));
        assert_eq!(resolve_xp(&s).value, 1.5);
    }

    #[test]
    fn other_kinds_do_not_leak_into_a_resolve() {
        let s = stack([
            xp(ModifierSource::Gear, Op::Add(0.5)),
            term(ModifierKind::Yield, ModifierSource::Gear, Op::Add(0.9)),
        ]);
        assert_eq!(resolve_xp(&s).value, 1.5);
        assert_eq!(resolve_xp(&s).trace.len(), 1);
    }

    #[test]
    fn a_base_override_replaces_the_kind_base() {
        let s = stack([xp(ModifierSource::Gear, Op::Mul(2.0))]);
        let r = s.resolve(ModifierKind::Xp, &ModifierScope::Global, Some(5.0), &CTX);
        assert_eq!(r.value, 10.0);
    }

    #[test]
    fn combat_stats_add_flat_values_per_stat() {
        let stat = |s: CombatStat, v: f64| Modifier {
            scope: ModifierScope::Stat(s),
            ..term(ModifierKind::CombatStat, ModifierSource::Gear, Op::Add(v))
        };
        let s = stack([
            stat(CombatStat::AttackBonus, 4.0),
            stat(CombatStat::DefenseBonus, 7.0),
        ]);
        let attack = ModifierScope::Stat(CombatStat::AttackBonus);
        let r = s.resolve(ModifierKind::CombatStat, &attack, None, &CTX);
        assert_eq!(r.value, 4.0);
    }

    #[test]
    fn source_ranks_leave_gaps_and_are_ordered() {
        let ranks: Vec<_> = [
            ModifierSource::Boost2x,
            ModifierSource::PostPrestigeBoost,
            ModifierSource::Blessing,
            ModifierSource::Pet,
            ModifierSource::Prestige,
            ModifierSource::Gear,
        ]
        .iter()
        .map(|s| s.rank())
        .collect();
        assert_eq!(ranks, [10, 20, 30, 35, 40, 50]);
    }
}
