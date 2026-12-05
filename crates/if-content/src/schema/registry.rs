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
