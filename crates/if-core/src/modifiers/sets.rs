//! Equipment sets: piece counting, active rows, `Gear` terms and client views (ADR 0003).
//!
//! Two caches keep the work off the hot path:
//! * [`SetIndex`] is built once per content: the item and tag lookups that find the candidate sets of an
//!   equipped item, and every threshold row already converted to modifier terms.
//! * [`SetCache`] remembers evaluations by what they depend on: the equipped items and the outcome of each
//!   relevant set's `requires`. The player state cannot be fingerprinted, so `requires` is re-asked on every call
//!   (a handful of cheap checks) and only the counting, the row selection and the term building are skipped.

use std::collections::{BTreeMap, BTreeSet};

use if_content::{
    CombatStat, Content, EquipmentData, EquipmentSetData, Explanation, ItemId, ModifierKind,
    ModifierOp, RequirementState, SetSelector, SetStacking, SkillId,
};

use super::gear::gear_term;
use super::stack::{Modifier, Provenance};

/// One equipped item: where it is worn (a state-model position such as `head`, used only to count each position
/// once) and its content entry.
#[derive(Debug, Clone, Copy)]
pub struct EquippedItem<'c> {
    pub pos: &'c str,
    pub id: &'c ItemId,
    pub data: &'c EquipmentData,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GearModifierView {
    pub kind: ModifierKind,
    pub skill: Option<SkillId>,
    pub stat: Option<CombatStat>,
    pub op: ModifierOp,
    /// Content units (percentage points for percent kinds); a `base`/`max` pair shows its `base`.
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThresholdView {
    pub pieces: u32,
    pub modifiers: Vec<GearModifierView>,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum InactiveReason {
    RequirementUnmet(Explanation),
}

/// What a client shows for one set that has at least one matching piece equipped.
#[derive(Debug, Clone, PartialEq)]
pub struct SetView<'c> {
    pub key: &'c str,
    /// Text key; the client resolves it.
    pub name: &'c str,
    pub stacking: SetStacking,
    pub pieces_counted: u32,
    pub pieces_matched: Vec<(&'c str, &'c ItemId)>,
    /// The `pieces` of the highest threshold ("3 of 6").
    pub pieces_max: u32,
    pub thresholds: Vec<ThresholdView>,
    pub inactive: Option<InactiveReason>,
}

/// The result of one evaluation.
#[derive(Debug, Clone, PartialEq)]
pub struct SetEvaluation<'c> {
    pub views: Vec<SetView<'c>>,
    /// `Gear` terms with `Provenance::SetBonus`, for the stack.
    pub modifiers: Vec<Modifier>,
}

struct IndexedSet<'c> {
    key: &'c str,
    data: &'c EquipmentSetData,
    /// The terms of each threshold row, built once.
    row_terms: Vec<Vec<Modifier>>,
    row_views: Vec<Vec<GearModifierView>>,
}

fn view_of(m: &if_content::GearModifier) -> Option<GearModifierView> {
    Some(GearModifierView {
        kind: m.kind,
        skill: m.skill.clone(),
        stat: m.stat,
        op: m.effective_op()?,
        value: match m.value {
            if_content::ModifierValue::Fixed(v)
            | if_content::ModifierValue::Scaled { base: v, .. } => v,
        },
    })
}

/// Lookups and converted rows of every set in a content. Built once; it borrows the content.
pub struct SetIndex<'c> {
    sets: Vec<IndexedSet<'c>>,
    by_item: BTreeMap<&'c str, Vec<usize>>,
    /// Indexed under the first tag of the selector; the other tags are checked when counting.
    by_tag: BTreeMap<&'c str, Vec<usize>>,
}

impl<'c> SetIndex<'c> {
    pub fn new(content: &'c Content) -> Self {
        let mut sets = Vec::new();
        let mut by_item: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        let mut by_tag: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for (key, data) in &content.equipment_sets {
            let at = sets.len();
            for item in &data.selector.items {
                by_item.entry(item.as_str()).or_default().push(at);
            }
            if let Some(tag) = data.selector.tags.first() {
                by_tag.entry(tag).or_default().push(at);
            }
            let row_terms = data
                .thresholds
                .iter()
                .map(|row| {
                    let provenance = Provenance::SetBonus {
                        set: key.clone(),
                        pieces: row.pieces,
                    };
                    row.modifiers
                        .iter()
                        .filter_map(|m| gear_term(m, provenance.clone()))
                        .collect()
                })
                .collect();
            let row_views = data
                .thresholds
                .iter()
                .map(|row| row.modifiers.iter().filter_map(view_of).collect())
                .collect();
            sets.push(IndexedSet {
                key: key.as_str(),
                data,
                row_terms,
                row_views,
            });
        }
        Self {
            sets,
            by_item,
            by_tag,
        }
    }

    fn matches(selector: &SetSelector, item: &EquippedItem<'_>) -> bool {
        if selector.items.is_empty() {
            !selector.tags.is_empty() && selector.tags.iter().all(|t| item.data.tags.contains(t))
        } else {
            selector.items.iter().any(|i| i == item.id)
        }
    }

    /// The equipped items deduplicated by position (the first one wins), in position order.
    fn normalise<'a>(equipped: &[EquippedItem<'a>]) -> Vec<EquippedItem<'a>> {
        let mut seen = BTreeSet::new();
        let mut out: Vec<_> = equipped
            .iter()
            .filter(|e| seen.insert(e.pos))
            .copied()
            .collect();
        out.sort_by_key(|e| e.pos);
        out
    }

    /// The sets that at least one equipped item may belong to, by set index.
    fn candidates(&self, equipped: &[EquippedItem<'_>]) -> BTreeSet<usize> {
        let mut out = BTreeSet::new();
        for e in equipped {
            out.extend(
                self.by_item
                    .get(e.id.as_str())
                    .into_iter()
                    .flatten()
                    .copied(),
            );
            for tag in &e.data.tags {
                out.extend(self.by_tag.get(tag.as_str()).into_iter().flatten().copied());
            }
        }
        out
    }

    /// Counts pieces per relevant set: `(set index, matched pieces)`, sets with at least one piece only.
    fn counted<'a>(&self, equipped: &[EquippedItem<'a>]) -> Vec<(usize, Vec<EquippedItem<'a>>)> {
        self.candidates(equipped)
            .into_iter()
            .filter_map(|at| {
                let selector = &self.sets[at].data.selector;
                let pieces: Vec<_> = equipped
                    .iter()
                    .filter(|e| Self::matches(selector, e))
                    .copied()
                    .collect();
                (!pieces.is_empty()).then_some((at, pieces))
            })
            .collect()
    }

    /// Evaluates without any cache. `state` answers each relevant set's `requires`.
    pub fn evaluate(
        &self,
        equipped: &[EquippedItem<'c>],
        state: &impl RequirementState,
    ) -> SetEvaluation<'c> {
        let equipped = Self::normalise(equipped);
        let counted = self.counted(&equipped);
        let met: Vec<bool> = counted
            .iter()
            .map(|(at, _)| self.sets[*at].data.requires.evaluate(state))
            .collect();
        self.build(&counted, &met, state)
    }

    fn build(
        &self,
        counted: &[(usize, Vec<EquippedItem<'c>>)],
        met: &[bool],
        state: &impl RequirementState,
    ) -> SetEvaluation<'c> {
        let mut views = Vec::new();
        let mut modifiers = Vec::new();
        for ((at, pieces), &met) in counted.iter().zip(met) {
            let set = &self.sets[*at];
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a set has at most one piece per equipment slot"
            )]
            let n = pieces.len() as u32;
            let reached: Vec<usize> = (0..set.data.thresholds.len())
                .filter(|&i| set.data.thresholds[i].pieces <= n)
                .collect();
            let active: &[usize] = match set.data.stacking {
                SetStacking::Cumulative => &reached,
                SetStacking::Highest => reached.last().map_or(&[], std::slice::from_ref),
            };
            let active: &[usize] = if met { active } else { &[] };
            for &i in active {
                modifiers.extend(set.row_terms[i].iter().cloned());
            }
            views.push(SetView {
                key: set.key,
                name: set.data.name.as_str(),
                stacking: set.data.stacking,
                pieces_counted: n,
                pieces_matched: pieces.iter().map(|p| (p.pos, p.id)).collect(),
                pieces_max: set.data.thresholds.last().map_or(0, |t| t.pieces),
                thresholds: set
                    .data
                    .thresholds
                    .iter()
                    .enumerate()
                    .map(|(i, row)| ThresholdView {
                        pieces: row.pieces,
                        modifiers: set.row_views[i].clone(),
                        active: active.contains(&i),
                    })
                    .collect(),
                inactive: (!met)
                    .then(|| InactiveReason::RequirementUnmet(set.data.requires.explain(state))),
            });
        }
        SetEvaluation { views, modifiers }
    }
}

/// What an evaluation depends on besides the content: the equipped items by position and the outcome of each
/// relevant set's `requires`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct CacheKey {
    equipped: Vec<(String, ItemId)>,
    requirements: Vec<(usize, bool)>,
}

/// How many distinct loadouts are remembered before the cache starts over.
const CACHE_LIMIT: usize = 32;

/// A [`SetIndex`] with a memo of its evaluations. Changing gear (or a set's `requires` flipping) is a new key;
/// asking again for the same loadout is a map lookup.
pub struct SetCache<'c> {
    index: SetIndex<'c>,
    memo: BTreeMap<CacheKey, SetEvaluation<'c>>,
    hits: u64,
    misses: u64,
}

impl<'c> SetCache<'c> {
    pub fn new(content: &'c Content) -> Self {
        Self {
            index: SetIndex::new(content),
            memo: BTreeMap::new(),
            hits: 0,
            misses: 0,
        }
    }

    pub fn index(&self) -> &SetIndex<'c> {
        &self.index
    }

    /// `(hits, misses)` since creation, for tests and diagnostics.
    pub fn stats(&self) -> (u64, u64) {
        (self.hits, self.misses)
    }

    pub fn clear(&mut self) {
        self.memo.clear();
    }

    pub fn evaluate(
        &mut self,
        equipped: &[EquippedItem<'c>],
        state: &impl RequirementState,
    ) -> &SetEvaluation<'c> {
        let equipped = SetIndex::normalise(equipped);
        let counted = self.index.counted(&equipped);
        let met: Vec<bool> = counted
            .iter()
            .map(|(at, _)| self.index.sets[*at].data.requires.evaluate(state))
            .collect();
        let key = CacheKey {
            equipped: equipped
                .iter()
                .map(|e| (e.pos.to_owned(), e.id.clone()))
                .collect(),
            requirements: counted
                .iter()
                .map(|(at, _)| *at)
                .zip(met.iter().copied())
                .collect(),
        };
        if self.memo.contains_key(&key) {
            self.hits += 1;
        } else {
            self.misses += 1;
            if self.memo.len() >= CACHE_LIMIT {
                self.memo.clear();
            }
            let built = self.index.build(&counted, &met, state);
            self.memo.insert(key.clone(), built);
        }
        &self.memo[&key]
    }

    /// The `Gear` terms of the sets, for the stack.
    pub fn modifiers(
        &mut self,
        equipped: &[EquippedItem<'c>],
        state: &impl RequirementState,
    ) -> Vec<Modifier> {
        self.evaluate(equipped, state).modifiers.clone()
    }

    pub fn views(
        &mut self,
        equipped: &[EquippedItem<'c>],
        state: &impl RequirementState,
    ) -> Vec<SetView<'c>> {
        self.evaluate(equipped, state).views.clone()
    }
}

/// Uncached one-shot form of [`SetCache::modifiers`].
pub fn set_modifiers<'c>(
    content: &'c Content,
    equipped: &[EquippedItem<'c>],
    state: &impl RequirementState,
) -> Vec<Modifier> {
    SetIndex::new(content).evaluate(equipped, state).modifiers
}

/// Uncached one-shot form of [`SetCache::views`].
pub fn set_views<'c>(
    content: &'c Content,
    equipped: &[EquippedItem<'c>],
    state: &impl RequirementState,
) -> Vec<SetView<'c>> {
    SetIndex::new(content).evaluate(equipped, state).views
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modifiers::{ModifierContext, ModifierScope, ModifierStack};
    use if_content::{GuildId, Table};
    use serde_json::json;
    use std::cell::Cell;

    struct State {
        mining: u32,
        asked: Cell<u32>,
    }

    impl State {
        fn new(mining: u32) -> Self {
            Self {
                mining,
                asked: Cell::new(0),
            }
        }
    }

    impl RequirementState for State {
        fn skill_level(&self, skill: &SkillId) -> u32 {
            self.asked.set(self.asked.get() + 1);
            if skill == "mining" { self.mining } else { 1 }
        }
        fn total_level(&self) -> u32 {
            0
        }
        fn combat_level(&self) -> u32 {
            0
        }
        fn guild_level(&self, _: &GuildId) -> u32 {
            0
        }
        fn has_flag(&self, _: &str) -> bool {
            false
        }
        fn has_entry(&self, _: Table, _: &str) -> bool {
            false
        }
        fn badges(&self) -> u32 {
            0
        }
    }

    fn xp(v: f64) -> serde_json::Value {
        json!({ "kind": "xp", "skill": "mining", "value": v })
    }

    /// Base content plus two sets: `named` (cumulative, mining 20) over the first three worn items and `forager`
    /// (highest, by tag).
    fn content() -> Content {
        let mut c = Content::from_dir(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../content/android_base"
        ))
        .unwrap();
        let keys: Vec<ItemId> = c.equipment.keys().take(3).cloned().collect();
        for k in &keys[..2] {
            c.equipment.get_mut(k).unwrap().tags.push("forager".into());
        }
        c.equipment
            .get_mut(&keys[2])
            .unwrap()
            .tags
            .push("forager".into());
        let named = json!({
            "name": "set_named",
            "selector": { "items": keys },
            "requires": { "skill_level": { "skill": "mining", "level": 20 } },
            "thresholds": [
                { "pieces": 2, "modifiers": [xp(5.0)] },
                { "pieces": 3, "modifiers": [xp(10.0)] }
            ]
        });
        let forager = json!({
            "name": "set_forager",
            "selector": { "tags": ["forager"] },
            "stacking": "highest",
            "thresholds": [
                { "pieces": 2, "modifiers": [xp(4.0)] },
                { "pieces": 3, "modifiers": [xp(9.0)] }
            ]
        });
        c.equipment_sets
            .insert("named".into(), serde_json::from_value(named).unwrap());
        c.equipment_sets
            .insert("forager".into(), serde_json::from_value(forager).unwrap());
        c
    }

    fn worn(c: &Content, n: usize) -> Vec<EquippedItem<'_>> {
        const POS: [&str; 3] = ["head", "body", "legs"];
        c.equipment
            .iter()
            .take(n)
            .zip(POS)
            .map(|((id, data), pos)| EquippedItem { pos, id, data })
            .collect()
    }

    fn xp_total(terms: Vec<Modifier>) -> f64 {
        let mut s = ModifierStack::new();
        for t in terms {
            s.push(t);
        }
        s.resolve(
            ModifierKind::Xp,
            &ModifierScope::Skill("mining".into()),
            None,
            &ModifierContext::default(),
        )
        .value
    }

    #[test]
    fn cumulative_adds_every_reached_row_highest_only_the_last() {
        let c = content();
        let state = State::new(50);
        // 3 pieces: named 5 + 10 (cumulative), forager only 9 (highest) -> 1 + 0.24
        let terms = set_modifiers(&c, &worn(&c, 3), &state);
        assert_eq!(terms.len(), 3);
        assert_eq!(xp_total(terms), 1.24);
        // 2 pieces: named 5, forager 4
        assert_eq!(xp_total(set_modifiers(&c, &worn(&c, 2), &state)), 1.09);
        // 1 piece: nothing reached, but the sets are relevant
        let one = worn(&c, 1);
        assert!(set_modifiers(&c, &one, &state).is_empty());
        assert_eq!(set_views(&c, &one, &state).len(), 2);
        assert!(set_views(&c, &[], &state).is_empty());
    }

    #[test]
    fn an_unmet_requirement_silences_one_set_but_its_pieces_still_count() {
        let c = content();
        let low = State::new(1);
        let e = worn(&c, 3);
        assert_eq!(xp_total(set_modifiers(&c, &e, &low)), 1.09); // forager alone
        let views = set_views(&c, &e, &low);
        let named = views.iter().find(|v| v.key == "named").unwrap();
        assert_eq!(named.pieces_counted, 3);
        assert!(matches!(
            named.inactive,
            Some(InactiveReason::RequirementUnmet(_))
        ));
        assert!(named.thresholds.iter().all(|t| !t.active));
        let forager = views.iter().find(|v| v.key == "forager").unwrap();
        assert!(forager.inactive.is_none());
    }

    #[test]
    fn views_describe_every_row() {
        let c = content();
        let views = set_views(&c, &worn(&c, 2), &State::new(50));
        let named = views.iter().find(|v| v.key == "named").unwrap();
        assert_eq!(named.pieces_max, 3);
        assert_eq!(named.pieces_matched.len(), 2);
        let active: Vec<_> = named.thresholds.iter().map(|t| t.active).collect();
        assert_eq!(active, [true, false]);
        assert_eq!(named.thresholds[0].modifiers[0].op, ModifierOp::Add);
        assert_eq!(named.thresholds[0].modifiers[0].value, 5.0);
        let forager = views.iter().find(|v| v.key == "forager").unwrap();
        assert_eq!(forager.stacking, SetStacking::Highest);
    }

    #[test]
    fn terms_carry_the_set_and_threshold() {
        let c = content();
        let terms = set_modifiers(&c, &worn(&c, 3), &State::new(50));
        let mut seen: Vec<_> = terms.iter().map(|t| t.provenance.clone()).collect();
        seen.sort();
        assert_eq!(
            seen,
            [
                Provenance::SetBonus {
                    set: "forager".into(),
                    pieces: 3
                },
                Provenance::SetBonus {
                    set: "named".into(),
                    pieces: 2
                },
                Provenance::SetBonus {
                    set: "named".into(),
                    pieces: 3
                },
            ]
        );
    }

    #[test]
    fn a_position_counts_once_and_order_does_not_matter() {
        let c = content();
        let state = State::new(50);
        let mut e = worn(&c, 3);
        let mut dup = e[0];
        dup.id = e[1].id;
        dup.data = e[1].data;
        e.push(dup); // second item on "head": ignored
        assert_eq!(set_modifiers(&c, &e, &state).len(), 3);
        let a = set_views(&c, &worn(&c, 3), &state);
        let mut rev = worn(&c, 3);
        rev.reverse();
        assert_eq!(a, set_views(&c, &rev, &state));
    }

    #[test]
    fn the_cache_hits_on_the_same_loadout_and_misses_on_a_change() {
        let c = content();
        let mut cache = SetCache::new(&c);
        let state = State::new(50);
        let three = worn(&c, 3);
        let first = cache.evaluate(&three, &state).clone();
        assert_eq!(cache.stats(), (0, 1));
        assert_eq!(*cache.evaluate(&three, &state), first);
        assert_eq!(cache.stats(), (1, 1));
        cache.evaluate(&worn(&c, 2), &state);
        assert_eq!(cache.stats(), (1, 2));
        // a flipped requirement is a different key
        let low = State::new(1);
        let silenced = cache.evaluate(&three, &low).clone();
        assert_eq!(cache.stats(), (1, 3));
        assert_ne!(silenced.modifiers.len(), first.modifiers.len());
        // and the cached answers equal the uncached ones
        assert_eq!(first, SetIndex::new(&c).evaluate(&three, &state));
        assert_eq!(silenced, SetIndex::new(&c).evaluate(&three, &low));
    }

    #[test]
    fn irrelevant_gear_never_asks_a_requirement() {
        let mut c = content();
        let outsider: ItemId = c.equipment.keys().nth(10).unwrap().clone();
        c.equipment.get_mut(&outsider).unwrap().tags.clear();
        let data = &c.equipment[&outsider];
        let e = [EquippedItem {
            pos: "head",
            id: &outsider,
            data,
        }];
        let state = State::new(50);
        let mut cache = SetCache::new(&c);
        assert!(cache.evaluate(&e, &state).views.is_empty());
        assert_eq!(state.asked.get(), 0);
    }

    #[test]
    fn the_memo_is_bounded() {
        let c = content();
        let mut cache = SetCache::new(&c);
        let state = State::new(50);
        for i in 0..(CACHE_LIMIT + 5) {
            let id = c.equipment.keys().nth(i).unwrap();
            let e = [EquippedItem {
                pos: "head",
                id,
                data: &c.equipment[id],
            }];
            cache.evaluate(&e, &state);
        }
        assert!(cache.memo.len() <= CACHE_LIMIT);
    }
}
