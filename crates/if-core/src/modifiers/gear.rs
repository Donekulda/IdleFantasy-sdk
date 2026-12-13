//! Gear boosts as modifier terms: the one place where content units become stack units.

use if_content::{
    EquipmentData, GearModifier, ItemId, ModifierKind, ModifierOp, ModifierValue, SkillId,
};

use super::kind::{ValueUnit, kind_spec};
use super::stack::{Modifier, ModifierScope, ModifierSource, Op, Origin, Provenance};

/// The value a term carries. A `Scaled` pair that reaches this point was not resolved against an item level (see
/// [`modifiers::heirloom`](super)), so it counts at its `base`: the item at level 1, the least it can give.
fn authored_value(v: ModifierValue) -> f64 {
    match v {
        ModifierValue::Fixed(v) | ModifierValue::Scaled { base: v, .. } => v,
    }
}

/// One gear entry as a `Gear` term with the given provenance, or `None` for an entry without an op (the validator
/// rejects those, so only unvalidated content gets here).
///
/// Content units become stack units: an `add` on a percent kind is percentage points (`5` is `+0.05`), an `add`
/// on a flat kind stays as authored, and a `mul` is a plain factor.
pub(crate) fn gear_term(m: &GearModifier, provenance: Provenance) -> Option<Modifier> {
    term(m, ModifierSource::Gear, provenance)
}

/// A content modifier entry as a term of `source`.
pub(crate) fn term(
    m: &GearModifier,
    source: ModifierSource,
    provenance: Provenance,
) -> Option<Modifier> {
    let value = authored_value(m.value);
    let op = match m.effective_op()? {
        ModifierOp::Mul => Op::Mul(value),
        ModifierOp::Add => Op::Add(match kind_spec(m.kind).unit {
            ValueUnit::Percent => value / 100.0,
            ValueUnit::Flat => value,
        }),
    };
    let scope = match (&m.skill, m.stat) {
        (_, Some(stat)) => ModifierScope::Stat(stat),
        (Some(skill), None) => ModifierScope::Skill(skill.clone()),
        (None, None) => ModifierScope::Global,
    };
    Some(Modifier {
        kind: m.kind,
        source,
        scope,
        op,
        origin: Origin::Earned,
        on_elder_isle: true,
        provenance,
    })
}

/// The terms of the equipped items: one `Gear` term per entry of `modifiers`, in the order of the items and of
/// their entries (the stack sorts them anyway). Heirlooms are expected to be resolved already.
///
/// `working_skill`: `Some(S)` leaves out the `tool_efficiency` entries scoped to skill `S`, because the planner
/// takes those tier-adjusted from `modifiers::tool` and nothing may be applied twice. Every other entry, a global
/// `tool_efficiency` included, is emitted unchanged. `None` leaves nothing out.
///
/// It does not look at sets and reads no state.
pub fn gear_modifiers<'c, K>(
    equipped: impl IntoIterator<Item = (K, &'c EquipmentData)>,
    working_skill: Option<&str>,
) -> Vec<Modifier>
where
    K: AsRef<str>,
{
    let mut out = Vec::new();
    for (key, item) in equipped {
        for m in &item.modifiers {
            let tier_adjusted = m.kind == ModifierKind::ToolEfficiency
                && working_skill.is_some()
                && m.skill.as_ref().map(SkillId::as_str) == working_skill;
            if tier_adjusted {
                continue;
            }
            out.extend(gear_term(m, Provenance::Item(ItemId::from(key.as_ref()))));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modifiers::{ModifierContext, ModifierStack};
    use if_content::Content;
    use serde_json::json;

    fn item(modifiers: serde_json::Value) -> EquipmentData {
        let mut e = Content::from_dir(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../content/android_base"
        ))
        .unwrap()
        .equipment["bronze_pickaxe"]
            .clone();
        e.modifiers = serde_json::from_value(modifiers).unwrap();
        e
    }

    fn resolve(kind: ModifierKind, scope: &ModifierScope, terms: Vec<Modifier>) -> f64 {
        let mut stack = ModifierStack::new();
        for t in terms {
            stack.push(t);
        }
        stack
            .resolve(kind, scope, None, &ModifierContext::default())
            .value
    }

    #[test]
    fn percentage_points_become_fractions_and_defaults_apply() {
        let it = item(json!([
            { "kind": "xp", "skill": "mining", "value": 5 },
            { "kind": "tool_efficiency", "skill": "mining", "value": 2.0 },
            { "kind": "sell_price", "op": "add", "value": 3 },
            { "kind": "combat_stat", "stat": "attack_bonus", "op": "add", "value": 4 },
            { "kind": "damage_taken", "op": "mul", "value": 0.95 },
        ]));
        let terms = gear_modifiers([("p", &it)], None);
        let ops: Vec<_> = terms.iter().map(|t| t.op).collect();
        assert_eq!(
            ops,
            [
                Op::Add(0.05),
                Op::Mul(2.0),
                Op::Add(0.03),
                Op::Add(4.0),
                Op::Mul(0.95)
            ]
        );
        assert!(terms.iter().all(|t| t.source == ModifierSource::Gear));
        assert!(
            terms
                .iter()
                .all(|t| t.provenance == Provenance::Item("p".into()))
        );
        assert_eq!(
            terms[3].scope,
            ModifierScope::Stat(if_content::CombatStat::AttackBonus)
        );
        assert_eq!(terms[0].scope, ModifierScope::Skill("mining".into()));
        assert_eq!(terms[4].scope, ModifierScope::Global);
    }

    #[test]
    fn a_global_xp_add_of_5_gives_105_percent() {
        let it = item(json!([{ "kind": "xp", "value": 5 }]));
        let v = resolve(
            ModifierKind::Xp,
            &ModifierScope::Skill("mining".into()),
            gear_modifiers([("p", &it)], None),
        );
        assert_eq!(v, 1.05);
    }

    #[test]
    fn the_working_skill_drops_only_its_own_tool_efficiency() {
        let it = item(json!([
            { "kind": "tool_efficiency", "skill": "mining", "value": 2.0 },
            { "kind": "tool_efficiency", "value": 1.5 },
            { "kind": "xp", "skill": "mining", "value": 5 },
        ]));
        let efficiency = |skill: Option<&str>| -> Vec<Op> {
            gear_modifiers([("p", &it)], skill)
                .into_iter()
                .filter(|t| t.kind == ModifierKind::ToolEfficiency)
                .map(|t| t.op)
                .collect()
        };
        assert_eq!(efficiency(Some("mining")), [Op::Mul(1.5)]);
        assert_eq!(efficiency(Some("fishing")), [Op::Mul(2.0), Op::Mul(1.5)]);
        assert_eq!(efficiency(None), [Op::Mul(2.0), Op::Mul(1.5)]);
        // the other kinds of the working skill stay
        let xp = gear_modifiers([("p", &it)], Some("mining"))
            .iter()
            .filter(|t| t.kind == ModifierKind::Xp)
            .count();
        assert_eq!(xp, 1);
    }

    #[test]
    fn a_planner_stack_does_not_count_the_tool_twice() {
        let it = item(json!([
            { "kind": "tool_efficiency", "skill": "mining", "value": 2.0 },
            { "kind": "tool_efficiency", "value": 1.5 },
        ]));
        let mut terms = gear_modifiers([("p", &it)], Some("mining"));
        // the planner adds the tier-adjusted 2.0 x 1.5 = 3.0 itself
        terms.push(Modifier {
            op: Op::Mul(3.0),
            ..terms[0].clone()
        });
        let v = resolve(
            ModifierKind::ToolEfficiency,
            &ModifierScope::Skill("mining".into()),
            terms,
        );
        assert_eq!(v, 4.5);
    }

    #[test]
    fn an_entry_without_an_op_is_left_out() {
        let mut it = item(json!([{ "kind": "sell_price", "op": "add", "value": 3 }]));
        it.modifiers[0].op = None;
        assert!(gear_modifiers([("p", &it)], None).is_empty());
    }

    #[test]
    fn an_unresolved_heirloom_pair_counts_at_its_base() {
        let c = Content::from_dir(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../content/android_base"
        ))
        .unwrap();
        let pick = &c.equipment["heirloom_pickaxe"];
        let t = gear_modifiers([("heirloom_pickaxe", pick)], None);
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].op, Op::Mul(1.25));
    }

    #[test]
    fn every_shipped_item_converts_cleanly() {
        let c = Content::from_dir(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../content/android_base"
        ))
        .unwrap();
        let total: usize = c.equipment.values().map(|e| e.modifiers.len()).sum();
        let terms = gear_modifiers(c.equipment.iter(), None);
        assert_eq!(terms.len(), total);
        assert!(total > 50);
    }
}
