//! Typed IDs: one newtype per kind of content entry (ADR 0006).
//!
//! An ID wraps the entry's key (`"iron_ore"`, `"spider_den"`) in a private `Arc<str>`: cloning is a reference
//! count bump and the representation can later change (for example to an interned number) without touching a
//! caller. On the wire an ID is the plain string (`#[serde(transparent)]`), so JSON content and saves are
//! unchanged. Different kinds do not convert into each other, which turns "an item key where a skill key
//! belongs" into a compile error.
//!
//! IDs are namespaced (ADR 0011): an entry of the pack namespace `mymod` is `mymod:iron_ore`. The namespace of
//! the active base pack is the default one and is left out, so the base's `iron_ore` stays `iron_ore` and every
//! key the SDK itself names (`mining`, `combat`) keeps working whatever base is loaded. While content is read,
//! a bare key gets the namespace of the file it is written in ([`qualify`]); outside loading (saves, commands)
//! an ID is taken as written.
//!
//! An ID is not proof that the entry exists: constructing one never checks anything. Existence is validated
//! where data enters the SDK (content load and [`Content::validate`](crate::Content::validate), save load,
//! commands).
//!
//! Every ID is `Borrow<str>`, with `Eq`, `Ord` and `Hash` identical to those of the string, so a
//! `BTreeMap<ItemId, V>` is queried with a `&str` (`map.get("iron_ore")`).

use std::borrow::Cow;
use std::cell::RefCell;
use std::sync::Arc;

/// The namespaces a content file is read in: its own (`data/<ns>/...`) and the active base's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Namespaces {
    pub file: Arc<str>,
    pub base: Arc<str>,
}

thread_local! {
    static READING: RefCell<Option<Namespaces>> = const { RefCell::new(None) };
}

/// Runs `f` (a parse of one content file) with bare IDs resolved in `ns`.
pub(crate) fn reading_in<R>(ns: &Namespaces, f: impl FnOnce() -> R) -> R {
    struct Reset(Option<Namespaces>);
    impl Drop for Reset {
        fn drop(&mut self) {
            READING.with(|r| *r.borrow_mut() = self.0.take());
        }
    }
    let _reset = Reset(READING.with(|r| r.borrow_mut().replace(ns.clone())));
    f()
}

/// The canonical form of `key` written in a file of namespace `file`: a bare key gets `file:`, and the base
/// namespace is dropped (`android_base:iron_ore` and a bare `iron_ore` in a base file are both `iron_ore`). A
/// bare reserved key ([`is_reserved`](crate::is_reserved): skills, SDK variables, ...) stays bare in every
/// namespace, so `combat` in a mod file is the SDK's `combat`; written out (`my_mod:combat`) it is the mod's own.
pub fn qualify<'a>(key: &'a str, file: &str, base: &str) -> Cow<'a, str> {
    match key.split_once(':') {
        Some((ns, rest)) if ns == base => Cow::Borrowed(rest),
        Some(_) => Cow::Borrowed(key),
        None if file == base || crate::schema::is_reserved(key) => Cow::Borrowed(key),
        None => Cow::Owned(format!("{file}:{key}")),
    }
}

/// `key` with `prefix` put in front of its local part: `enhanced_` + `mymod:brew` is `mymod:enhanced_brew`.
pub fn prefixed(prefix: &str, key: &str) -> String {
    match key.split_once(':') {
        Some((ns, rest)) => format!("{ns}:{prefix}{rest}"),
        None => format!("{prefix}{key}"),
    }
}

/// Deserializes an ID string, qualified when content is being read.
fn read_id<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Arc<str>, D::Error> {
    let key = <Cow<'de, str> as serde::Deserialize>::deserialize(deserializer)?;
    Ok(READING.with(|r| match &*r.borrow() {
        Some(ns) => Arc::from(qualify(&key, &ns.file, &ns.base)),
        None => Arc::from(key),
    }))
}

/// Deserializes an untyped key (`Key`) that names a content entry, qualified like a typed ID.
pub(crate) fn read_key<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<String, D::Error> {
    read_id(deserializer).map(|k| k.to_string())
}

/// Deserializes an optional rune reference: an item ID, qualified like one, or the special value `all`.
pub(crate) fn read_rune_or_all<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<String>, D::Error> {
    let key = <Option<Cow<'de, str>> as serde::Deserialize>::deserialize(deserializer)?;
    Ok(key.map(|key| {
        if key == "all" {
            key.into_owned()
        } else {
            READING.with(|r| match &*r.borrow() {
                Some(ns) => qualify(&key, &ns.file, &ns.base).into_owned(),
                None => key.into_owned(),
            })
        }
    }))
}

macro_rules! id_type {
    ($($(#[$meta:meta])* $name:ident),+ $(,)?) => {$(
        $(#[$meta])*
        #[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize)]
        #[serde(transparent)]
        pub struct $name(Arc<str>);

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                read_id(deserializer).map(Self)
            }
        }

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
    fn keys_are_qualified_only_while_content_is_read() {
        let ns = Namespaces {
            file: "mymod".into(),
            base: "android_base".into(),
        };
        let read = |json: &str| reading_in(&ns, || serde_json::from_str::<ItemId>(json).unwrap());
        assert_eq!(read("\"sword\""), "mymod:sword");
        assert_eq!(read("\"android_base:sword\""), "sword");
        assert_eq!(read("\"other:sword\""), "other:sword");
        assert_eq!(
            serde_json::from_str::<ItemId>("\"sword\"").unwrap(),
            "sword"
        );
    }

    #[test]
    fn base_files_keep_bare_keys_and_prefixes_go_after_the_namespace() {
        assert_eq!(qualify("ore", "android_base", "android_base"), "ore");
        assert_eq!(prefixed("enhanced_", "mymod:brew"), "mymod:enhanced_brew");
        assert_eq!(prefixed("enhanced_", "brew"), "enhanced_brew");
    }

    #[test]
    fn display_is_the_key_and_debug_names_the_kind() {
        let id = EnemyId::from("rat");
        assert_eq!(id.to_string(), "rat");
        assert_eq!(format!("{id:?}"), "EnemyId(\"rat\")");
    }
}
