//! Typed IDs: one newtype per kind of content entry (ADR 0006).
//!
//! An ID wraps the entry's key (`"iron_ore"`, `"spider_den"`) in a private `Arc<str>`: cloning is a reference
//! count bump and the representation can later change (for example to an interned number) without touching a
//! caller. On the wire an ID is the plain string (`#[serde(transparent)]`), so JSON content and saves are
//! unchanged. Different kinds do not convert into each other, which turns "an item key where a skill key
//! belongs" into a compile error.
//!
//! An ID is not proof that the entry exists: constructing one never checks anything. Existence is validated
//! where data enters the SDK (content load and [`Content::validate`](crate::Content::validate), save load,
//! commands).
//!
//! Every ID is `Borrow<str>`, with `Eq`, `Ord` and `Hash` identical to those of the string, so a
//! `BTreeMap<ItemId, V>` is queried with a `&str` (`map.get("iron_ore")`).

use std::sync::Arc;

macro_rules! id_type {
    ($($(#[$meta:meta])* $name:ident),+ $(,)?) => {$(
        $(#[$meta])*
        #[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
        #[serde(transparent)]
        pub struct $name(Arc<str>);

        impl $name {
            /// Wraps `id` without checking that an entry with this key exists.
            pub fn new(id: impl Into<Arc<str>>) -> Self {
                Self(id.into())
            }

            /// The key as it appears in content files and saves.
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.debug_tuple(stringify!($name)).field(&&*self.0).finish()
            }
        }

        impl From<&str> for $name {
            fn from(id: &str) -> Self {
                Self(Arc::from(id))
            }
        }

        impl From<String> for $name {
            fn from(id: String) -> Self {
                Self(Arc::from(id))
            }
        }

        impl AsRef<str> for $name {
            fn as_ref(&self) -> &str {
                &self.0
            }
        }

        // Sound because the derived `Eq`, `Ord` and `Hash` delegate to `Arc<str>`, which delegates to `str`.
        impl std::borrow::Borrow<str> for $name {
            fn borrow(&self) -> &str {
                &self.0
            }
        }

        impl PartialEq<str> for $name {
            fn eq(&self, other: &str) -> bool {
                &*self.0 == other
            }
        }

        impl PartialEq<&str> for $name {
            fn eq(&self, other: &&str) -> bool {
                &*self.0 == *other
            }
        }
    )+};
}

id_type! {
    /// An item that can sit in an inventory: gear, ores, gems, logs, fish, bones, runes, crops and recipe
    /// products. Every content table whose entries are items shares this kind.
    ItemId,
    /// A group of items in `items.json` (`ores`, `bars`, `weapons`, ...).
    ItemCategoryId,
    /// A skill (`mining`), or the pseudo skill `combat` where a field allows it.
    SkillId,
    /// A guild: a skill key or a combat guild key (`warriors`, `archers`, `mages`).
    GuildId,
    /// A combat enemy (`enemies.json`).
    EnemyId,
    /// A combat dungeon (`dungeons/*.json`).
    DungeonId,
    /// A skilling dungeon (`skilling_dungeons/*.json`), a different key space from [`DungeonId`].
    SkillingDungeonId,
    /// A boss or raid boss (`raid_bosses.json`).
    BossId,
    /// A hireable raid mercenary (`mercenaries.json`).
    MercenaryId,
    /// An equipment set (`equipment_sets.json`).
    EquipmentSetId,
    /// A blessing (`blessings.json`).
    BlessingId,
    /// A combat spell (`spells.json`).
    SpellId,
    /// A recipe of any of the six recipe tables (smithing, cooking, fletching, crafting, herblore,
    /// construction); they share one key space. A recipe key often equals the item it makes, but the two are
    /// different things: convert explicitly where that is meant.
    RecipeId,
    /// A quest (`quests.json`).
    QuestId,
    /// A daily or weekly quest template (`daily_quests.json`, `weekly_quests.json`).
    QuestTemplateId,
    /// A guild quest (`guild_quests.json`).
    GuildQuestId,
    /// A guild daily quest template (`guild_daily_quests.json`).
    GuildDailyQuestId,
    /// A seasonal event (`seasonal_events.json`).
    SeasonalEventId,
    /// A pet (`pets.json`).
    PetId,
    /// A pet arena creature (`pet_arena.json`).
    CreatureId,
    /// A marketplace category (`marketplace.json`).
    MarketCategoryId,
    /// A carnival prize (`carnival_prizes.json`).
    CarnivalPrizeId,
    /// A town building (`buildings.json`).
    BuildingId,
    /// A house piece (`house_tiles.json` `items`).
    HouseItemId,
    /// A sphere (`spheres.json`).
    SphereId,
    /// An effect (`effects.json`).
    EffectId,
    /// A named number (`variables.json`).
    VariableId,
    /// A curve (`curves.json`).
    CurveId,
    /// A trade route (`trade_routes/*.json`).
    TradeRouteId,
    /// An agility course (`agility_courses.json`).
    AgilityCourseId,
    /// A thieving target (`thieving_npcs.json`).
    ThievingNpcId,
    /// A tree (`trees.json`); the log it drops is an [`ItemId`].
    TreeId,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, HashMap};

    #[test]
    fn maps_are_queried_by_str() {
        let tree: BTreeMap<ItemId, u32> = [(ItemId::from("iron_ore"), 1)].into();
        assert_eq!(tree.get("iron_ore"), Some(&1));
        assert_eq!(tree.get("coal"), None);
        let hash: HashMap<ItemId, u32> = [(ItemId::from("iron_ore"), 1)].into();
        assert_eq!(hash.get("iron_ore"), Some(&1));
    }

    #[test]
    fn ordering_and_equality_match_the_string() {
        let (a, b) = (ItemId::from("a"), ItemId::from("b"));
        assert!(a < b);
        assert_eq!(a, "a");
        assert_eq!(a, *"a");
        assert_eq!(ItemId::new("a"), ItemId::from(String::from("a")));
    }

    #[test]
    fn serde_is_the_plain_string_also_as_a_map_key() {
        let id = SkillId::from("mining");
        assert_eq!(serde_json::to_string(&id).unwrap(), "\"mining\"");
        assert_eq!(serde_json::from_str::<SkillId>("\"mining\"").unwrap(), id);
        let map: BTreeMap<ItemId, u32> = serde_json::from_str(r#"{"iron_ore": 2}"#).unwrap();
        assert_eq!(serde_json::to_string(&map).unwrap(), r#"{"iron_ore":2}"#);
    }

    #[test]
    fn display_is_the_key_and_debug_names_the_kind() {
        let id = EnemyId::from("rat");
        assert_eq!(id.to_string(), "rat");
        assert_eq!(format!("{id:?}"), "EnemyId(\"rat\")");
    }
}
