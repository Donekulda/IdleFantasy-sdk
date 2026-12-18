//! The active set (spheres and effects), the policy and the potion pouch.

use if_content::{Action, Content, EffectId, ItemId, ModifierKind, SkillId, SourceClass, SphereId};
use if_core::active::{ActiveError, ActiveSourceId, Applier, Policy, Reason, Subject, Until};
use if_core::modifiers::{
    Modifier, ModifierContext, ModifierScope, ModifierSource, ModifierStack, Op, Origin,
    Provenance, SkipReason,
};
use if_core::state::GameState;
use if_core::time::{ClockVars, GameTime, Timestamp};
use serde_json::json;

mod common;
use common::Mem;

const DAY_TICKS: u64 = 24 * 3600 * 10;

fn content() -> Content {
    let effect = |extra: serde_json::Value| {
        let mut base = json!({ "doc": "test", "lasts": { "hours": 24 }, "group": "blessing",
            "refresh": "extend", "modifier_source": "blessing",
            "modifiers": [ { "kind": "xp", "op": "mul", "value": 1.05 } ] });
        base.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        base
    };
    let layer = Mem::new()
        .table(
            "effects",
            json!({
                "focus": effect(json!({})),
                "stone_skin": effect(json!({ "modifiers": [] })),
                "post_boost": { "doc": "test", "lasts": { "hours": 48 }, "refresh": "replace",
                    "modifier_source": "post_prestige_boost",
                    "modifiers": [ { "kind": "xp", "value": 100 } ] },
                "stacking": { "doc": "test", "lasts": "session", "refresh": "stack", "stack_max": 2 },
                "charged": { "doc": "test", "lasts": { "charges": 2 }, "refresh": "replace" },
            }),
        )
        .table(
            "spheres",
            json!({
                "relic_night": { "doc": "Lets blessings work on the Isle.", "kind": "event", "activation": "always",
                    "rules": [ { "effect": "allow", "action": "apply_modifier", "selector": { "sources": { "blessing": "*" } } },
                               { "effect": "allow", "action": "apply_modifier", "selector": { "sources": { "pet": "*" } } } ] },
                "no_shops": { "doc": "test", "kind": "event", "activation": "always", "extends": ["quiet"] },
                "quiet": { "doc": "test", "kind": "event", "activation": "always",
                    "rules": [ { "effect": "deny", "action": "buy", "selector": { "table": "shops", "except": ["bakery"] } } ] },
            }),
        );
    let c = common::with_mod(&layer).unwrap();
    let report = c.validate();
    assert!(report.is_ok(), "{report:?}");
    c
}

fn effect(id: &str) -> EffectId {
    EffectId::from(id)
}

fn sphere(id: &str) -> SphereId {
    SphereId::from(id)
}

fn state() -> GameState {
    GameState::new(1, Timestamp(0))
}

fn apply(s: &mut GameState, c: &Content, id: &str, now: u64) -> Result<(), ActiveError> {
    s.apply_effect(
        c,
        &effect(id),
        GameTime(now),
        &ClockVars::default().config(),
        None,
        Applier::Player { replace: None },
    )
    .map(|_| ())
}

fn until(s: &GameState, id: &str) -> Option<Until> {
    s.active()
        .get(&ActiveSourceId::Effect(effect(id)))
        .and_then(|e| e.until)
}

fn on_isle(c: &Content) -> GameState {
    let mut s = state();
    s.set_flag("elder_isle_unlocked");
    s.enter_sphere(c, &sphere("elder_isle"), GameTime(0))
        .unwrap();
    s
}

#[test]
fn a_new_game_is_in_the_standard_mode_on_the_mainland() {
    let s = state();
    let entries: Vec<_> = s
        .active()
        .entries()
        .iter()
        .map(|e| e.source.clone())
        .collect();
    assert_eq!(
        entries,
        [
            ActiveSourceId::Sphere(sphere("standard")),
            ActiveSourceId::Sphere(sphere("mainland"))
        ]
    );
}

#[test]
fn the_same_blessing_extends_and_a_different_one_is_refused_at_the_limit() {
    let c = content();
    let mut s = state();
    apply(&mut s, &c, "focus", 0).unwrap();
    apply(&mut s, &c, "focus", 100).unwrap();
    assert_eq!(until(&s, "focus"), Some(Until::At(GameTime(2 * DAY_TICKS))));

    let version = s.active().version();
    assert_eq!(
        apply(&mut s, &c, "stone_skin", 0),
        Err(ActiveError::GroupFull {
            active: vec![effect("focus")]
        })
    );
    assert_eq!(s.active().version(), version, "a refusal changes nothing");

    let cfg = ClockVars::default().config();
    let replace = Applier::Player {
        replace: Some(effect("focus")),
    };
    s.apply_effect(&c, &effect("stone_skin"), GameTime(0), &cfg, None, replace)
        .unwrap();
    assert!(until(&s, "focus").is_none() && until(&s, "stone_skin").is_some());
}

#[test]
fn automatic_sources_never_replace() {
    let c = content();
    let mut s = state();
    apply(&mut s, &c, "focus", 0).unwrap();
    let cfg = ClockVars::default().config();
    let refused = s.apply_effect(
        &c,
        &effect("stone_skin"),
        GameTime(0),
        &cfg,
        None,
        Applier::Auto,
    );
    assert!(matches!(refused, Err(ActiveError::GroupFull { .. })));
}

#[test]
fn effects_end_at_a_cycle_boundary_after_charges_or_with_the_session() {
    let c = content();
    let cfg = ClockVars::default().config();
    let mut s = state();
    apply(&mut s, &c, "focus", 1).unwrap();
    apply(&mut s, &c, "stacking", 0).unwrap();
    apply(&mut s, &c, "stacking", 0).unwrap();
    apply(&mut s, &c, "stacking", 0).unwrap();
    apply(&mut s, &c, "charged", 0).unwrap();
    let stacks = s
        .active()
        .get(&ActiveSourceId::Effect(effect("stacking")))
        .unwrap()
        .stacks;
    assert_eq!(stacks, 2);

    // The blessing is due at one day and one tick: it stays until the next boundary.
    assert!(s.expire_effects(&cfg, GameTime(DAY_TICKS + 599)).is_empty());
    assert_eq!(
        s.expire_effects(&cfg, GameTime(DAY_TICKS + 600)),
        [effect("focus")]
    );

    assert!(!s.use_charge(&effect("charged")));
    assert!(s.use_charge(&effect("charged")), "the last charge ends it");
    assert_eq!(s.end_session_effects(), [effect("stacking")]);
    assert_eq!(s.active().entries().len(), 2, "only the spheres are left");
}

#[test]
fn a_realm_replaces_the_realm_and_the_game_mode_is_fixed() {
    let c = content();
    let mut s = state();
    assert!(matches!(
        s.enter_sphere(&c, &sphere("elder_isle"), GameTime(0)),
        Err(ActiveError::RequirementNotMet { .. })
    ));
    let s = on_isle(&c);
    let ids: Vec<_> = s
        .active()
        .entries()
        .iter()
        .map(|e| e.source.clone())
        .collect();
    assert!(!ids.contains(&ActiveSourceId::Sphere(sphere("mainland"))));
    assert!(ids.contains(&ActiveSourceId::Sphere(sphere("elder_isle"))));
}

fn subject(source: SourceClass, kind: ModifierKind) -> Subject<'static> {
    Subject {
        source: Some(source),
        kind: Some(kind),
        ..Subject::default()
    }
}

#[test]
fn the_elder_isle_denies_what_android_skips() {
    use ModifierKind as K;
    use SourceClass as S;
    let c = content();
    let s = on_isle(&c);
    let policy = Policy::compile(s.active(), &c);
    let denied = |source, kind| {
        !policy
            .decide(Action::ApplyModifier, &subject(source, kind))
            .allowed
    };
    for (source, kind) in [
        (S::Boost2x, K::Xp),
        (S::PostPrestigeBoost, K::Xp),
        (S::Blessing, K::Coins),
        (S::Pet, K::Coins),
        (S::Prestige, K::Xp),
        (S::Prestige, K::Yield),
        (S::Gear, K::ToolEfficiency),
        (S::Gear, K::Xp),
    ] {
        assert!(denied(source, kind), "{source:?} {kind:?}");
    }
    for (source, kind) in [(S::Gear, K::CombatStat), (S::Prestige, K::DamageDealt)] {
        assert!(!denied(source, kind), "{source:?} {kind:?}");
    }
    let mainland = state();
    let policy = Policy::compile(mainland.active(), &c);
    assert!(
        policy
            .decide(Action::ApplyModifier, &subject(S::Boost2x, K::Xp))
            .allowed
    );
}

#[test]
fn an_allow_lifts_only_an_overridable_deny() {
    let c = content();
    let mut s = on_isle(&c);
    s.enter_sphere(&c, &sphere("relic_night"), GameTime(0))
        .unwrap();
    let policy = Policy::compile(s.active(), &c);
    let blessing = subject(SourceClass::Blessing, ModifierKind::Xp);
    assert!(policy.decide(Action::ApplyModifier, &blessing).allowed);
    let pet = policy.decide(
        Action::ApplyModifier,
        &subject(SourceClass::Pet, ModifierKind::Coins),
    );
    assert!(!pet.allowed);
    assert!(matches!(pet.reason, Some(Reason::Sphere { source, .. })
        if source == ActiveSourceId::Sphere(sphere("elder_isle"))));
}

#[test]
fn rules_are_inherited_and_except_leaves_ids_out() {
    let c = content();
    let mut s = state();
    s.enter_sphere(&c, &sphere("no_shops"), GameTime(0))
        .unwrap();
    let policy = Policy::compile(s.active(), &c);
    let buy = |key| {
        policy
            .decide(
                Action::Buy,
                &Subject {
                    table: Some("shops"),
                    key: Some(key),
                    ..Subject::default()
                },
            )
            .allowed
    };
    assert!(!buy("armoury") && buy("bakery"));
}

#[test]
fn denied_terms_are_skipped_by_the_stack() {
    let c = content();
    let mut s = state();
    apply(&mut s, &c, "focus", 0).unwrap();
    let cfg = ClockVars::default().config();
    s.apply_effect(
        &c,
        &effect("post_boost"),
        GameTime(0),
        &cfg,
        Some("mining".to_owned()),
        Applier::Auto,
    )
    .unwrap();

    let mut stack = ModifierStack::new();
    for term in s.active().modifiers(&c) {
        stack.push(term);
    }
    stack.push(Modifier {
        kind: ModifierKind::Xp,
        source: ModifierSource::Gear,
        scope: ModifierScope::Global,
        op: Op::Add(0.10),
        origin: Origin::Earned,
        on_elder_isle: true,
        provenance: Provenance::None,
    });
    let mining = ModifierScope::Skill(SkillId::from("mining"));
    let resolve = |s: &GameState, scope: &ModifierScope| {
        let policy = Policy::compile(s.active(), &c);
        stack.resolve_with(
            ModifierKind::Xp,
            scope,
            None,
            &ModifierContext::default(),
            |t| policy.denies_modifier(t),
        )
    };
    assert!((resolve(&s, &mining).value - 2.1 * 1.05).abs() < 1e-9);
    let fishing = ModifierScope::Skill(SkillId::from("fishing"));
    assert!(
        (resolve(&s, &fishing).value - 1.1 * 1.05).abs() < 1e-9,
        "the boost is mining's"
    );

    s.set_flag("elder_isle_unlocked");
    s.enter_sphere(&c, &sphere("elder_isle"), GameTime(0))
        .unwrap();
    let on_isle = resolve(&s, &mining);
    assert!((on_isle.value - 1.0).abs() < 1e-9);
    assert!(
        on_isle
            .trace
            .iter()
            .all(|t| t.skipped == Some(SkipReason::Denied))
    );
}

#[test]
fn the_pouch_is_locked_while_combat_runs_and_loses_the_used_potions() {
    let c = content();
    let mut s = state();
    let potion = ItemId::from("attack_potion");
    s.add_item(&c, &potion, 5).unwrap();
    s.add_item(&c, &ItemId::from("iron_ore"), 1).unwrap();
    assert!(matches!(
        s.pouch_put(&c, 0, &ItemId::from("iron_ore"), 1),
        Err(ActiveError::NotAPotion { .. })
    ));
    assert!(matches!(
        s.pouch_put(&c, 1, &potion, 1),
        Err(ActiveError::NoSuchPouchSlot { .. })
    ));
    s.pouch_put(&c, 0, &potion, 3).unwrap();
    assert_eq!(
        s.inventory().count("attack_potion"),
        2,
        "moved into the pouch"
    );

    let carried = s.begin_combat();
    assert_eq!(carried, [(potion.clone(), 3)]);
    assert_eq!(s.pouch_clear(0), Err(ActiveError::PouchLocked));
    assert_eq!(
        s.pouch_put(&c, 0, &potion, 1),
        Err(ActiveError::PouchLocked)
    );

    s.settle_combat(&[(potion.clone(), 2)]);
    assert_eq!(s.pouch().contents().collect::<Vec<_>>(), [(&potion, 1)]);
    s.pouch_clear(0).unwrap();
    assert_eq!(s.inventory().count("attack_potion"), 3);
}

#[test]
fn an_enhanced_brew_of_a_mod_is_a_potion() {
    let mut brew = common::base_table("herblore_recipes")["attack_brew"].clone();
    brew["materials"] = json!({ "android_base:potato": 2 });
    let layer = Mem::new().with(
        "data/my_mod/herblore_recipes/brews.json",
        json!({ "my_brew": brew }),
    );
    let c = common::with_mod(&layer).unwrap();
    for item in [
        "my_mod:my_brew",
        "my_mod:enhanced_my_brew",
        "attack_brew",
        "enhanced_attack_brew",
    ] {
        assert!(
            if_core::active::is_potion(&c, &ItemId::from(item)),
            "{item}"
        );
    }
    assert!(!if_core::active::is_potion(
        &c,
        &ItemId::from("my_mod:enhanced_attack_brew")
    ));
}
