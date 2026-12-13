//! The facade exposes the member crates under one name.

use sdk::skills::Level;
use sdk::skills::xp::xp_for_level;
use sdk::{CombatStyle, Content, EquipSlot};

#[test]
fn a_client_needs_only_the_sdk_crate() {
    // `embedded()` is the small `example` pack (ADR 0011), not android_base.
    let c = Content::embedded().unwrap();
    assert_eq!(xp_for_level(Level::MAX), 13_034_431);
    assert_eq!(c.equipment["adamantite_sword"].slot, EquipSlot::Weapon);
    assert_eq!(
        c.equipment["adamantite_sword"].combat_style,
        Some(CombatStyle::Attack)
    );
    assert_eq!(sdk::economy::mercantile::trade_pct(99), 25);
    assert_eq!(
        sdk::content::Content::embedded().unwrap().equipment.len(),
        c.equipment.len()
    );
}

#[test]
fn the_version_is_the_workspace_version() {
    assert_eq!(sdk::version(), env!("CARGO_PKG_VERSION"));
    assert!(!sdk::version().is_empty());
}
