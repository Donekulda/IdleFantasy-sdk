//! Keys the game defines in code rather than in a JSON table (Android: `Skills`, `CombatGuilds`,
//! and items that exist only as string resources).

/// Every skill key (Android `Skills.ALL`), in display order.
pub const SKILLS: &[&str] = &[
    // Gathering
    "mining",
    "fishing",
    "woodcutting",
    "farming",
    "agility",
    "thieving",
    // Crafting
    "smithing",
    "cooking",
    "fletching",
    "crafting",
    "firemaking",
    "runecrafting",
    "herblore",
    "construction",
    // Combat
    "attack",
    "strength",
    "defense",
    "ranged",
    "magic",
    "hitpoints",
    "prayer",
    // Support
    "mercantile",
    "slayer",
];

/// Combat guild keys (Android `CombatGuilds`); capes can be tied to a guild instead of a skill.
pub const COMBAT_GUILDS: &[&str] = &["warriors", "archers", "mages"];

/// Pseudo-skill meaning "every combat skill" in enemy XP drops, quests and pets.
pub const COMBAT_XP: &str = "combat";

/// Items that appear in drop tables, recipes or shops but belong to no data table, so only a name
/// string defines them on Android. Update when a file references an item that is not listed anywhere.
pub const UNLISTED_ITEMS: &[&str] = &[
    // Currencies and tokens.
    "coins",
    "rune_essence",
    "carnival_ticket",
    "race_change_token",
    "ancient_treasure",
    // Skill drop tables and quest rewards.
    "abyss_wisp",
    "ancient_branch",
    "ancient_turtle",
    "bird_nest",
    "black_pearl",
    "bread",
    "cinder_hawk",
    "crab",
    "deepwater_serpent",
    "diamond_necklace",
    "diamond_ring",
    "dragon_hide",
    "elder_log",
    "enchanted_bark",
    "flour",
    "golden_leaf",
    "grove_fawn",
    "hellhound_hide",
    "herb_seed",
    "herb",
    "magma_salamander",
    "mahogany_log",
    "nature_rune",
    "old_boot",
    "oyster",
    "pearl",
    "rare_herb",
    "ruby_ring",
    "seaweed",
    "serpent_hide",
    "shadow_silk",
    "sweetcorn_seed",
    "sweetcorn",
    "teak_log",
    "thread",
    "tidal_sprite",
    "tree_seed",
    "troll_hide",
    // Dropped by the farming skill table but named by no Android string (upstream gap).
    "wheat",
    "wyvern_hide",
];

/// Variables the SDK reads by name. Packs supply their values; the names are the SDK's.
pub const SDK_VARIABLES: &[&str] = &[
    "blessing_limit",
    "chance_scale",
    "chaos_intervention_max",
    "chaos_intervention_max_extra",
    "clock_bounty_refill_cooldown",
    "clock_daily_limits",
    "clock_daily_quests",
    "clock_event_windows",
    "clock_guild_dailies",
    "clock_purchase_limits",
    "clock_seasonal_bounty_refresh",
    "clock_skew_tolerance_seconds",
    "clock_weekly_quests",
    "cycle_seconds",
    "entropy",
    "inventory_slots",
    "max_stack",
    "offline_cap",
    "offline_efficiency",
    "pouch_slots",
    "pouch_stack",
    "ticks_per_game_second",
];

/// Flags the SDK reads or sets by name (content flags and player-state flags).
pub const SDK_FLAGS: &[&str] = &[
    "anticheat_enabled",
    "clock_trust_enabled",
    crate::legacy::MONUMENT_FLAG,
    crate::legacy::STORY_FLAG,
];

/// Other keys SDK code names: cape ties to hitpoints and the carnival, the `dock` building that boss gates
/// need, and `all` for `infinite_runes`.
pub const SDK_KEYS: &[&str] = &["hp", "carnival", "dock", "all"];

/// Whether `key` is a reserved ID (ADR 0011): a key SDK code names, which means the same entry in every pack.
/// A bare reserved key never gets a pack namespace; packs supply or override the data behind it but cannot
/// add reserved keys. Everything else belongs to the namespace of the pack that writes it.
pub fn is_reserved(key: &str) -> bool {
    static RESERVED: std::sync::LazyLock<std::collections::HashSet<&'static str>> =
        std::sync::LazyLock::new(|| {
            [
                SKILLS,
                COMBAT_GUILDS,
                &[COMBAT_XP],
                UNLISTED_ITEMS,
                SDK_VARIABLES,
                SDK_FLAGS,
                SDK_KEYS,
            ]
            .concat()
            .into_iter()
            .collect()
        });
    RESERVED.contains(key)
}
