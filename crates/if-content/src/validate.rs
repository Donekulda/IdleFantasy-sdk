//! Cross-reference validation: every key one file uses to point at another must resolve.

#![allow(
    clippy::wildcard_imports,
    reason = "the schema module re-exports every content type"
)]

use std::collections::BTreeSet;

use crate::schema::*;
use crate::table::Table;
use crate::{Content, ValidationIssue, ValidationReport};

struct Check<'a> {
    c: &'a Content,
    items: BTreeSet<ItemId>,
    issues: Vec<ValidationIssue>,
    warnings: Vec<ValidationIssue>,
}

pub(crate) fn run(c: &Content) -> ValidationReport {
    let mut v = Check {
        c,
        items: c.items().clone(),
        issues: Vec::new(),
        warnings: Vec::new(),
    };
    v.skills_and_gathering();
    v.recipes();
    v.combat();
    v.quests();
    v.world();
    v.tower();
    v.equipment_sets();
    v.armour_recipes();
    v.armour_materials();
    v.seasonal();
    v.requirements();
    v.naming();
    v.variables_and_curves();
    v.spheres_and_effects();
    ValidationReport {
        errors: v.issues,
        warnings: v.warnings,
    }
}

/// Every key an inventory can hold.
pub(crate) fn item_universe(c: &Content) -> BTreeSet<ItemId> {
    let mut s: BTreeSet<ItemId> = UNLISTED_ITEMS.iter().map(|s| ItemId::from(*s)).collect();
    // Recipe keys are recipe ids; in these tables the key is also the item the recipe makes.
    let made = |keys: Vec<&RecipeId>| -> Vec<ItemId> {
        keys.into_iter().map(|k| ItemId::from(k.as_str())).collect()
    };
    s.extend(c.item_categories.values().flatten().cloned());
    s.extend(c.equipment.keys().cloned());
    s.extend(c.ores.keys().cloned());
    s.extend(c.gems.keys().cloned());
    s.extend(c.logs.keys().cloned());
    s.extend(c.fish.keys().cloned());
    s.extend(c.bones.keys().cloned());
    s.extend(c.runes.keys().cloned());
    s.extend(c.trees.values().map(|t| t.log_name.clone()));
    for r in c.cooking_recipes.values() {
        s.insert(r.raw_item.clone());
        s.insert(r.cooked_item.clone());
    }
    s.extend(made(c.smithing_recipes.keys().collect()));
    s.extend(made(c.fletching_recipes.keys().collect()));
    s.extend(made(c.crafting_recipes.keys().collect()));
    s.extend(made(c.construction_recipes.keys().collect()));
    for k in c.herblore_recipes.keys() {
        s.insert(ItemId::from(k.as_str()));
        s.insert(ItemId::from(crate::id::prefixed("enhanced_", k.as_str())));
    }
    for crop in c.crops.values() {
        s.insert(crop.id.clone());
        s.insert(crop.seed_name.clone());
    }
    s.extend(
        c.marketplace
            .values()
            .flat_map(|cat| cat.items.keys().cloned()),
    );
    s
}

impl Check<'_> {
    /// Builds the issue for `path` inside the entry `entry` of `table`; layer and file come from the entry's
    /// origin. Single-object tables use the empty entry key.
    fn issue(
        &self,
        table: Table,
        entry: &(impl AsRef<str> + ?Sized),
        path: &str,
        message: impl Into<String>,
    ) -> ValidationIssue {
        let c = self.c;
        let entry = entry.as_ref();
        let (layer, file) = if let Some(o) = c.origin(table, entry) {
            (c.packs()[o.pack].id.clone(), o.path.to_string())
        } else {
            let base = c.base_namespace();
            (
                base.to_owned(),
                format!("{}/{base}/{}/", crate::table::DATA_DIR, table.dir()),
            )
        };
        let key = match (entry, path) {
            ("", p) => p.to_owned(),
            (e, "") => e.to_owned(),
            (e, p) => format!("{e}.{p}"),
        };
        ValidationIssue {
            layer,
            file,
            key,
            message: message.into(),
        }
    }

    /// Reports an error: content that cannot be used.
    fn bad(
        &mut self,
        table: Table,
        entry: &(impl AsRef<str> + ?Sized),
        path: &str,
        message: impl Into<String>,
    ) {
        let issue = self.issue(table, entry, path, message);
        self.issues.push(issue);
    }

    /// Reports a warning: tolerated for mods, rejected by CI for the shipped base.
    fn warn(
        &mut self,
        table: Table,
        entry: &(impl AsRef<str> + ?Sized),
        path: &str,
        message: impl Into<String>,
    ) {
        let issue = self.issue(table, entry, path, message);
        self.warnings.push(issue);
    }

    fn item(
        &mut self,
        table: Table,
        entry: &(impl AsRef<str> + ?Sized),
        path: &str,
        item: &ItemId,
    ) {
        if !self.items.contains(item) {
            self.bad(table, entry, path, format!("unknown item `{item}`"));
        }
    }

    fn skill(
        &mut self,
        table: Table,
        entry: &(impl AsRef<str> + ?Sized),
        path: &str,
        skill: &SkillId,
    ) {
        self.skill_or(table, entry, path, skill, &[]);
    }

    /// A skill key, or one of the `extra` context-specific pseudo values.
    fn skill_or(
        &mut self,
        table: Table,
        entry: &(impl AsRef<str> + ?Sized),
        path: &str,
        skill: &(impl AsRef<str> + ?Sized),
        extra: &[&str],
    ) {
        let skill = skill.as_ref();
        if !SKILLS.contains(&skill) && !extra.contains(&skill) {
            self.bad(table, entry, path, format!("unknown skill `{skill}`"));
        }
    }

    fn items_of<'m>(
        &mut self,
        table: Table,
        entry: &(impl AsRef<str> + ?Sized),
        path: &str,
        map: impl IntoIterator<Item = &'m ItemId>,
    ) {
        for item in map {
            self.item(table, entry, &format!("{path}.{item}"), item);
        }
    }

    fn skills_of<'m>(
        &mut self,
        table: Table,
        entry: &(impl AsRef<str> + ?Sized),
        path: &str,
        map: impl IntoIterator<Item = &'m SkillId>,
    ) {
        self.skills_of_or(table, entry, path, map, &[]);
    }

    fn skills_of_or<'m>(
        &mut self,
        table: Table,
        entry: &(impl AsRef<str> + ?Sized),
        path: &str,
        map: impl IntoIterator<Item = &'m SkillId>,
        extra: &[&str],
    ) {
        for skill in map {
            self.skill_or(table, entry, &format!("{path}.{skill}"), skill, extra);
        }
    }

    fn skills_and_gathering(&mut self) {
        let c = self.c;
        for (k, s) in &c.skills {
            let Some(g) = &s.gathering else { continue };
            for (lvl, table) in &g.drop_tables {
                for (i, d) in table.iter().enumerate() {
                    let path = format!("drop_tables.{lvl}[{i}].item");
                    self.item(Table::Skills, k, &path, &d.item);
                }
            }
        }
        for (k, t) in &c.trees {
            self.item(Table::Trees, k, "log_name", &t.log_name);
        }
        for (n, npc) in &c.thieving_npcs {
            for (i, l) in npc.loot_table.iter().enumerate() {
                let path = format!("loot_table[{i}].item");
                self.item(Table::ThievingNpcs, n, &path, &l.item);
            }
        }
        for (k, crop) in &c.crops {
            self.item(Table::Crops, k, "seed_name", &crop.seed_name);
        }
        for (k, e) in &c.equipment {
            let t = Table::Equipment;
            self.skills_of(t, k, "requirements", e.requirements.keys());
            if let Some(s) = &e.cape_skill {
                // Capes also tie to a combat guild, hitpoints (`hp`) or the carnival.
                let extra = [COMBAT_GUILDS, &["hp", "carnival"]].concat();
                self.skill_or(t, k, "cape_skill", s, &extra);
            }
            if let Some(s) = &e.heirloom_skill {
                self.skill(t, k, "heirloom_skill", s);
            }
            self.gear_modifiers(k, e);
            self.tags(k, e);
            if let Some(r) = &e.infinite_runes
                && r != "all"
                && !c.runes.contains_key(r.as_str())
            {
                self.bad(t, k, "infinite_runes", format!("unknown rune `{r}`"));
            }
        }
        for (k, s) in &c.spells {
            if !c.runes.contains_key(&s.rune_type) {
                let message = format!("unknown rune `{}`", s.rune_type);
                self.bad(Table::Spells, k, "rune_type", message);
            }
        }
        for k in c.slayer_tasks.keys() {
            if !c.enemies.contains_key(k) {
                self.bad(Table::SlayerTasks, k, "", "no enemy with this key");
            }
        }
    }

    /// Tag rules (V21): a tag is a non-empty string without surrounding whitespace (error); repeating a tag on one
    /// item is a warning.
    fn tags(&mut self, key: &ItemId, e: &EquipmentData) {
        let t = Table::Equipment;
        let mut seen = BTreeSet::new();
        for (i, tag) in e.tags.iter().enumerate() {
            let path = format!("tags[{i}]");
            if tag.is_empty() || tag.trim() != tag {
                self.bad(
                    t,
                    key,
                    &path,
                    "a tag must be non-empty without surrounding whitespace",
                );
            } else if !seen.insert(tag.as_str()) {
                self.warn(t, key, &path, format!("tag `{tag}` is listed twice"));
            }
        }
    }

    /// The rules for one list of gear boosts (V20; also used for set rows, V23): one entry per effective (kind,
    /// scope, op), a usable `op`, matching scope fields, known skills, values inside the kind's range, and
    /// `base`/`max` only where `heirloom` is true.
    fn modifier_list(
        &mut self,
        t: Table,
        key: &(impl AsRef<str> + ?Sized),
        prefix: &str,
        list: &[GearModifier],
        heirloom: bool,
    ) {
        let mut seen = BTreeSet::new();
        for (i, m) in list.iter().enumerate() {
            let at = |field: &str| format!("{prefix}[{i}].{field}");
            let op = m.effective_op();
            if op.is_none() {
                let message = format!("kind `{:?}` has no default `op`; state one", m.kind);
                self.bad(t, key, &at("op"), message);
            }
            if !seen.insert((m.kind, m.skill.clone(), m.stat, op)) {
                let message = "duplicate modifier (same kind, scope and op) in one list";
                self.bad(t, key, &at("kind"), message);
            }
            match (m.kind, &m.skill, m.stat) {
                (ModifierKind::CombatStat, Some(_), _) => {
                    self.bad(
                        t,
                        key,
                        &at("skill"),
                        "a `combat_stat` modifier cannot be skill-scoped",
                    );
                }
                (ModifierKind::CombatStat, None, None) => {
                    self.bad(
                        t,
                        key,
                        &at("stat"),
                        "a `combat_stat` modifier needs a `stat`",
                    );
                }
                (kind, _, Some(_)) if kind != ModifierKind::CombatStat => {
                    self.bad(
                        t,
                        key,
                        &at("stat"),
                        "`stat` is only valid on a `combat_stat` modifier",
                    );
                }
                _ => {}
            }
            if let Some(s) = &m.skill {
                self.skill(t, key, &at("skill"), s);
            }
            let (values, scaled): (&[f64], bool) = match &m.value {
                ModifierValue::Fixed(v) => (&[*v][..], false),
                ModifierValue::Scaled { base, max } => (&[*base, *max][..], true),
            };
            if let Some(op) = op {
                let range = m.kind.value_range(op);
                if values.iter().any(|v| !v.is_finite() || !range.contains(v)) {
                    let message = format!(
                        "value outside the allowed range {}..={} for `{op:?}`",
                        range.start(),
                        range.end()
                    );
                    self.bad(t, key, &at("value"), message);
                }
            }
            if scaled {
                if !heirloom {
                    self.bad(
                        t,
                        key,
                        &at("base"),
                        "`base`/`max` are only valid on a heirloom",
                    );
                } else if let ModifierValue::Scaled { base, max } = m.value
                    && base > max
                {
                    self.warn(t, key, &at("base"), "heirloom `base` exceeds `max`");
                }
            }
        }
    }

    /// Gear boost rules (V20) for one item: the modifier list rules plus the heirloom base-stat warnings.
    fn gear_modifiers(&mut self, key: &ItemId, e: &EquipmentData) {
        let t = Table::Equipment;
        let heirloom = e.heirloom_skill.is_some();
        self.modifier_list(t, key, "modifiers", &e.modifiers, heirloom);
        if let Some(b) = &e.heirloom_base {
            let stats = [
                ("attack_bonus", b.attack_bonus, Some(e.attack_bonus)),
                ("strength_bonus", b.strength_bonus, Some(e.strength_bonus)),
                ("defense_bonus", b.defense_bonus, Some(e.defense_bonus)),
                (
                    "ranged_attack_bonus",
                    b.ranged_attack_bonus,
                    e.ranged_attack_bonus,
                ),
                (
                    "ranged_strength_bonus",
                    b.ranged_strength_bonus,
                    e.ranged_strength_bonus,
                ),
                (
                    "magic_attack_bonus",
                    b.magic_attack_bonus,
                    e.magic_attack_bonus,
                ),
                (
                    "magic_damage_bonus",
                    b.magic_damage_bonus,
                    e.magic_damage_bonus,
                ),
            ];
            for (name, base, max) in stats {
                if max.is_some_and(|max| base > max) {
                    let message = format!("heirloom_base `{name}` exceeds the maximum stat");
                    self.warn(t, key, &format!("heirloom_base.{name}"), message);
                }
            }
        }
    }

    fn recipes(&mut self) {
        let c = self.c;
        for (k, r) in &c.smithing_recipes {
            self.items_of(Table::SmithingRecipes, k, "materials", r.materials.keys());
        }
        for (k, r) in &c.crafting_recipes {
            self.items_of(Table::CraftingRecipes, k, "materials", r.materials.keys());
        }
        for (k, r) in &c.construction_recipes {
            let t = Table::ConstructionRecipes;
            self.items_of(t, k, "materials", r.materials.keys());
        }
        for (k, r) in &c.herblore_recipes {
            self.items_of(Table::HerbloreRecipes, k, "materials", r.materials.keys());
        }
        for (k, r) in &c.fletching_recipes {
            let t = Table::FletchingRecipes;
            self.items_of(t, k, "materials", r.materials.keys());
            self.skills_of(t, k, "requirements", r.requirements.keys());
            if r.item_name.as_str() != k.as_str() {
                let message = format!("`{}` differs from the key", r.item_name);
                self.bad(t, k, "item_name", message);
            }
        }
    }

    fn combat(&mut self) {
        let c = self.c;
        for (k, e) in &c.enemies {
            let t = Table::Enemies;
            self.skills_of_or(t, k, "xp_drops", e.xp_drops.keys(), &[COMBAT_XP]);
            for (i, d) in e.drop_table.iter().enumerate() {
                self.item(t, k, &format!("drop_table[{i}].item"), &d.item);
            }
            for (i, d) in e.always_drops.iter().enumerate() {
                self.item(t, k, &format!("always_drops[{i}].item"), &d.item);
            }
        }
        for (k, d) in &c.dungeons {
            let t = Table::Dungeons;
            for (i, s) in d.enemy_spawns.iter().enumerate() {
                if !c.enemies.contains_key(&s.enemy) {
                    let path = format!("enemy_spawns[{i}].enemy");
                    self.bad(t, k, &path, format!("unknown enemy `{}`", s.enemy));
                }
            }
            for (i, r) in d.rare_drops.iter().enumerate() {
                self.item(t, k, &format!("rare_drops[{i}].item"), &r.item);
            }
            if let Some(ev) = &d.event_key
                && !c.seasonal_events.contains_key(ev)
            {
                self.bad(t, k, "event_key", format!("unknown seasonal event `{ev}`"));
            }
        }
        for (k, d) in &c.skilling_dungeons {
            let t = Table::SkillingDungeons;
            self.skill(t, k, "skill", &d.skill);
            for (lvl, table) in &d.drop_tables {
                for (i, r) in table.iter().enumerate() {
                    self.item(t, k, &format!("drop_tables.{lvl}[{i}].item"), &r.item);
                }
            }
            for (field, dungeon) in [
                ("unlock_dungeon", Some(&d.unlock_dungeon)),
                (
                    "requires_previous_unlock",
                    d.requires_previous_unlock.as_ref(),
                ),
            ] {
                if let Some(dn) = dungeon
                    && !c.dungeons.contains_key(dn)
                {
                    self.bad(t, k, field, format!("unknown dungeon `{dn}`"));
                }
            }
            if u32::try_from(d.note_texts.len()).unwrap_or(u32::MAX) < d.note_threshold {
                let message = "fewer note texts than `note_threshold`";
                self.bad(t, k, "note_texts", message);
            }
        }
        for (k, b) in &c.bosses {
            let t = Table::Bosses;
            self.skills_of(t, k, "xp_rewards", b.xp_rewards.keys());
            self.items_of(t, k, "common_loot.items", b.common_loot.items.keys());
            for (i, r) in b.rare_drops.iter().enumerate() {
                self.item(t, k, &format!("rare_drops[{i}].item"), &r.item);
            }
            if let Some(p) = &b.pet
                && !c.pets.contains_key(&p.id)
            {
                self.bad(t, k, "pet.id", format!("unknown pet `{}`", p.id));
            }
            if let Some(ev) = &b.event_key
                && !c.seasonal_events.contains_key(ev)
            {
                self.bad(t, k, "event_key", format!("unknown seasonal event `{ev}`"));
            }
        }
    }

    fn quests(&mut self) {
        let c = self.c;
        for (k, q) in &c.quests {
            let t = Table::Quests;
            self.skill_or(t, k, "skill", &q.skill, &[COMBAT_XP]);
            if let Some(p) = &q.requires_previous
                && !c.quests.contains_key(p)
            {
                self.bad(t, k, "requires_previous", format!("unknown quest `{p}`"));
            }
            if let Some(d) = &q.requires_dungeon_unlock
                && !c.dungeons.contains_key(d)
            {
                let message = format!("unknown dungeon `{d}`");
                self.bad(t, k, "requires_dungeon_unlock", message);
            }
            self.items_of(t, k, "rewards.items", q.rewards.items.keys());
        }
        for q in &c.daily_quests {
            self.skill_or(Table::DailyQuests, &q.id, "skill", &q.skill, &[COMBAT_XP]);
        }
        for q in &c.weekly_quests {
            self.skill_or(Table::WeeklyQuests, &q.id, "skill", &q.skill, &[COMBAT_XP]);
        }
        for (k, q) in &c.guild_quests {
            let t = Table::GuildQuests;
            self.items_of(t, k, "rewards.items", q.rewards.items.keys());
        }
        for q in &c.guild_daily_quests {
            let t = Table::GuildDailyQuests;
            self.items_of(t, &q.id, "rewards.items", q.rewards.items.keys());
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one flat pass over the world tables, one block per table"
    )]
    fn world(&mut self) {
        let c = self.c;
        for (k, p) in &c.carnival_prizes {
            let t = Table::CarnivalPrizes;
            self.skills_of(t, k, "requirements", p.requirements.keys());
        }
        for (cat, category) in &c.marketplace {
            self.items_of(Table::Marketplace, cat, "items", category.items.keys());
        }
        for (k, b) in &c.town_buildings {
            for (i, tier) in b.tiers.iter().enumerate() {
                let path = format!("tiers[{i}].materials");
                self.items_of(Table::TownBuildings, k, &path, tier.materials.keys());
            }
        }
        let house = Table::HouseTiles;
        for (k, t) in &c.house_tiles.items {
            self.items_of(
                house,
                "",
                &format!("items.{k}.materials"),
                t.materials.keys(),
            );
            for (field, target) in [("rotates_to", &t.rotates_to), ("name_key", &t.name_key)] {
                if let Some(target) = target
                    && !c.house_tiles.items.contains_key(target)
                {
                    let message = format!("unknown house item `{target}`");
                    self.bad(house, "", &format!("items.{k}.{field}"), message);
                }
            }
        }
        for (list, tiers) in [
            ("rooms", &c.house_tiles.rooms),
            ("expansion", &c.house_tiles.expansion),
        ] {
            for (i, t) in tiers.iter().enumerate() {
                let path = format!("{list}[{i}].materials");
                self.items_of(house, "", &path, t.materials.keys());
            }
        }
        for (k, tree) in &c.prestige_trees {
            let t = Table::PrestigeTrees;
            self.skill(t, k, "skill", &tree.skill);
            for path in &tree.paths {
                for n in &path.nodes {
                    let at = format!("{}.{}.unlock", path.key, n.id);
                    if let Some(u) = &n.unlock
                        && !self.recipe_exists(u)
                    {
                        self.bad(t, k, &at, format!("unknown recipe `{u}`"));
                    }
                    let unlocks = n.effect == PrestigeEffect::UnlockRecipe;
                    if unlocks && n.unlock.is_none() {
                        self.bad(
                            t,
                            k,
                            &at,
                            "an `unlock_recipe` node needs an `unlock` recipe",
                        );
                    } else if !unlocks && n.unlock.is_some() {
                        self.bad(
                            t,
                            k,
                            &at,
                            "`unlock` is only valid on an `unlock_recipe` node",
                        );
                    }
                }
            }
        }
        for (k, p) in &c.pets {
            let extra = [COMBAT_XP, "all", "coins"];
            self.skill_or(Table::Pets, k, "boosted_skill", &p.boosted_skill, &extra);
        }
        let arena = &c.pet_arena;
        let t = Table::PetArena;
        for (zi, z) in arena.zones.iter().enumerate() {
            for cr in &z.creatures {
                if !arena.creatures.contains_key(cr) {
                    let path = format!("zones[{zi}].creatures");
                    self.bad(t, "", &path, format!("unknown creature `{cr}`"));
                }
            }
            for (i, l) in z.loot.iter().enumerate() {
                self.item(t, "", &format!("zones[{zi}].loot[{i}].item"), &l.item);
            }
        }
        for (ti, trainer) in arena.trainers.iter().enumerate() {
            for cr in &trainer.team {
                if !arena.creatures.contains_key(cr) {
                    let path = format!("trainers[{ti}].team");
                    self.bad(t, "", &path, format!("unknown creature `{cr}`"));
                }
            }
            let path = format!("trainers[{ti}].reward_items");
            self.items_of(t, "", &path, trainer.reward_items.keys());
        }
        self.items_of(t, "", "treats", arena.treats.keys());
        if let Some(u) = &arena.ultimate {
            if !c.pets.contains_key(&u.pet_drop) {
                let message = format!("unknown pet `{}`", u.pet_drop);
                self.bad(t, "", "ultimate.pet_drop", message);
            }
            for (i, l) in u.loot.iter().enumerate() {
                self.item(t, "", &format!("ultimate.loot[{i}].item"), &l.item);
            }
        }
    }

    /// Tower rules (V22): the tiers start at floor 1 and ascend, every spawn is a known enemy with weight >= 1, and
    /// the scaling window and multipliers make sense.
    fn tower(&mut self) {
        let c = self.c;
        let t = Table::Tower;
        let tower = &c.tower;
        if tower.recommended_level.per_floor == 0 || tower.recommended_level.cap == 0 {
            self.bad(
                t,
                "",
                "recommended_level",
                "`per_floor` and `cap` must be at least 1",
            );
        }
        if tower
            .tiers
            .first()
            .is_none_or(|first| first.from_floor != 1)
        {
            self.bad(
                t,
                "",
                "tiers[0].from_floor",
                "the first tier must start at floor 1",
            );
        }
        for (i, tier) in tower.tiers.iter().enumerate() {
            if i > 0 && tier.from_floor <= tower.tiers[i - 1].from_floor {
                let at = format!("tiers[{i}].from_floor");
                self.bad(t, "", &at, "tiers must start at strictly increasing floors");
            }
            if tier.enemy_spawns.is_empty() {
                self.bad(
                    t,
                    "",
                    &format!("tiers[{i}].enemy_spawns"),
                    "a tier needs at least one spawn",
                );
            }
            for (j, spawn) in tier.enemy_spawns.iter().enumerate() {
                let at = format!("tiers[{i}].enemy_spawns[{j}]");
                if !c.enemies.contains_key(&spawn.enemy) {
                    let message = format!("unknown enemy `{}`", spawn.enemy);
                    self.bad(t, "", &format!("{at}.enemy"), message);
                }
                if spawn.weight == 0 {
                    self.bad(t, "", &format!("{at}.weight"), "weight must be at least 1");
                }
            }
        }
        let s = tower.scaling;
        if s.start_floor >= s.end_floor {
            self.bad(t, "", "scaling.start_floor", "must be below `end_floor`");
        }
        for (name, v) in [("hp_extra", s.hp_extra), ("stat_extra", s.stat_extra)] {
            if !v.is_finite() || v < 0.0 {
                self.bad(
                    t,
                    "",
                    &format!("scaling.{name}"),
                    "must be a finite number, not negative",
                );
            }
        }
    }

    /// Equipment set rules (V23). Errors: an unknown item, a selector with neither or both of `items` and
    /// `tags`, no thresholds, `pieces` of 0 or not strictly increasing, a row that needs more pieces than the
    /// selector can match worn together, a row without modifiers, and any modifier-list error (V20). Warnings:
    /// a tag no item carries (mods may add some), and rows that look like a mistake for the set's `stacking`.
    fn equipment_sets(&mut self) {
        let c = self.c;
        let t = Table::EquipmentSets;
        for (k, set) in &c.equipment_sets {
            let selector = &set.selector;
            let matched: Vec<&EquipmentData> =
                match (selector.items.is_empty(), selector.tags.is_empty()) {
                    (true, true) => {
                        self.bad(t, k, "selector", "a selector needs `items` or `tags`");
                        Vec::new()
                    }
                    (false, false) => {
                        self.bad(
                            t,
                            k,
                            "selector",
                            "a selector is either `items` or `tags`, not both",
                        );
                        Vec::new()
                    }
                    (false, true) => {
                        let mut found = Vec::new();
                        for (i, item) in selector.items.iter().enumerate() {
                            if let Some(e) = c.equipment.get(item) {
                                found.push(e);
                            } else {
                                let at = format!("selector.items[{i}]");
                                self.bad(t, k, &at, format!("unknown equipment item `{item}`"));
                            }
                        }
                        found
                    }
                    (true, false) => {
                        let mut every_tag_exists = true;
                        for (i, tag) in selector.tags.iter().enumerate() {
                            if !c.equipment.values().any(|e| e.has_tag(tag)) {
                                every_tag_exists = false;
                                let at = format!("selector.tags[{i}]");
                                self.warn(t, k, &at, format!("no item carries the tag `{tag}`"));
                            }
                        }
                        let all: Vec<_> = c
                            .equipment
                            .values()
                            .filter(|e| selector.tags.iter().all(|tag| e.has_tag(tag)))
                            .collect();
                        if all.is_empty() && every_tag_exists {
                            self.warn(t, k, "selector.tags", "no item carries all of these tags");
                        }
                        all
                    }
                };
            let capacity = worn_together(&matched);
            if set.thresholds.is_empty() {
                self.bad(t, k, "thresholds", "a set needs at least one threshold");
            }
            for (i, row) in set.thresholds.iter().enumerate() {
                let at = |field: &str| format!("thresholds[{i}].{field}");
                if row.pieces == 0 {
                    self.bad(t, k, &at("pieces"), "pieces must be at least 1");
                } else if i > 0 && row.pieces <= set.thresholds[i - 1].pieces {
                    self.bad(t, k, &at("pieces"), "pieces must increase strictly");
                }
                if !matched.is_empty() && row.pieces as usize > capacity {
                    let message = format!(
                        "needs {} pieces but the selector matches at most {capacity} worn together",
                        row.pieces
                    );
                    self.bad(t, k, &at("pieces"), message);
                }
                if row.modifiers.is_empty() {
                    self.bad(
                        t,
                        k,
                        &at("modifiers"),
                        "a threshold needs at least one modifier",
                    );
                }
                let prefix = format!("thresholds[{i}].modifiers");
                self.modifier_list(t, k, &prefix, &row.modifiers, false);
            }
            self.stacking_warnings(k, set);
        }
    }

    /// Warnings that depend on how the rows of a set combine.
    fn stacking_warnings(&mut self, key: &EquipmentSetId, set: &EquipmentSetData) {
        let t = Table::EquipmentSets;
        let target = |m: &GearModifier| (m.kind, m.skill.clone(), m.stat);
        for (i, row) in set.thresholds.iter().enumerate().skip(1) {
            let earlier = &set.thresholds[..i];
            match set.stacking {
                SetStacking::Cumulative => {
                    for (j, m) in row.modifiers.iter().enumerate() {
                        let repeated = earlier.iter().flat_map(|r| &r.modifiers).any(|o| {
                            target(o) == target(m)
                                && o.effective_op() == m.effective_op()
                                && o.value == m.value
                        });
                        if repeated {
                            let at = format!("thresholds[{i}].modifiers[{j}]");
                            let message = "repeats a lower row's modifier unchanged; in `cumulative` mode it would apply twice";
                            self.warn(t, key, &at, message);
                        }
                    }
                }
                SetStacking::Highest => {
                    let here: BTreeSet<_> = row.modifiers.iter().map(target).collect();
                    let dropped: BTreeSet<_> = earlier
                        .iter()
                        .flat_map(|r| &r.modifiers)
                        .map(target)
                        .filter(|k| !here.contains(k))
                        .collect();
                    for (kind, _, _) in dropped {
                        let at = format!("thresholds[{i}].modifiers");
                        let message = format!(
                            "drops `{kind:?}` that an earlier row had; in `highest` mode rows are totals"
                        );
                        self.warn(t, key, &at, message);
                    }
                }
            }
        }
    }

    /// Armour recipe rules (V24, port of Android `LightArmorTest` "every hide and robe recipe makes wearable armour of its
    /// style"). Every crafting recipe of kind `ranged_armour` or `magic_armour` needs an equipment entry with the same key
    /// whose `combat_style` is the recipe's style, whose slot is head, body, legs or boots, and whose offence bonus for that
    /// style is above 0. Each failure is its own error, on the equipment entry.
    fn armour_recipes(&mut self) {
        let c = self.c;
        let t = Table::Equipment;
        for (k, r) in &c.crafting_recipes {
            let Some(style) = armour_style(&r.kind) else {
                continue;
            };
            let Some(item) = c.equipment.get(k.as_str()) else {
                let message = format!("armour recipe `{k}` has no equipment entry");
                self.bad(Table::CraftingRecipes, k, "", message);
                continue;
            };
            if item.combat_style != Some(style) {
                let message = format!(
                    "`{k}` is a {} recipe, so it must have combat_style {style:?}",
                    r.kind
                );
                self.bad(t, k, "combat_style", message);
            }
            if !ARMOUR_SLOTS.contains(&item.slot) {
                let message = format!("`{k}` is armour but sits in slot {:?}", item.slot);
                self.bad(t, k, "slot", message);
            }
            let (field, offence) = match style {
                CombatStyle::Ranged => ("ranged_attack_bonus", item.ranged_attack_bonus),
                _ => ("magic_attack_bonus", item.magic_attack_bonus),
            };
            if offence.unwrap_or(0) <= 0 {
                let message = format!("`{k}` needs a {style:?} offence bonus above 0");
                self.bad(t, k, field, message);
            }
        }
    }

    /// Armour material rules (V25, port of Android `LightArmorTest` "every armour material can be obtained"). Warning: an
    /// input of an armour or `material` recipe that no enemy drop (`drop_table`, `always_drops`), dungeon rare drop,
    /// gathering or thieving loot, rune or crafting recipe provides. Broader than Android, which reads only enemy
    /// `drop_table`, runes and recipe keys; mods may source a material elsewhere, so it is not an error.
    fn armour_materials(&mut self) {
        let c = self.c;
        let mut sources: BTreeSet<&str> = BTreeSet::new();
        for e in c.enemies.values() {
            sources.extend(e.drop_table.iter().map(|d| d.item.as_str()));
            sources.extend(e.always_drops.iter().map(|d| d.item.as_str()));
        }
        for d in c.dungeons.values() {
            sources.extend(d.rare_drops.iter().map(|d| d.item.as_str()));
        }
        for g in c.skills.values().filter_map(|s| s.gathering.as_ref()) {
            for table in g.drop_tables.values() {
                sources.extend(table.iter().map(|d| d.item.as_str()));
            }
        }
        for npc in c.thieving_npcs.values() {
            sources.extend(npc.loot_table.iter().map(|l| l.item.as_str()));
        }
        sources.extend(c.trees.values().map(|t| t.log_name.as_str()));
        sources.extend(c.runes.keys().map(ItemId::as_str));
        sources.extend(c.crafting_recipes.keys().map(RecipeId::as_str));
        for (k, r) in &c.crafting_recipes {
            if armour_style(&r.kind).is_none() && r.kind != "material" {
                continue;
            }
            for material in r.materials.keys() {
                if !sources.contains(material.as_str()) {
                    let path = format!("materials.{material}");
                    let message =
                        format!("`{material}` has no drop, gathering, rune or recipe source");
                    self.warn(Table::CraftingRecipes, k, &path, message);
                }
            }
        }
    }

    fn recipe_exists(&self, key: &RecipeId) -> bool {
        let c = self.c;
        c.smithing_recipes.contains_key(key)
            || c.fletching_recipes.contains_key(key)
            || c.crafting_recipes.contains_key(key)
            || c.construction_recipes.contains_key(key)
            || c.herblore_recipes.contains_key(key)
            || c.cooking_recipes.contains_key(key)
    }

    fn seasonal(&mut self) {
        let c = self.c;
        let t = Table::SeasonalEvents;
        for (k, e) in &c.seasonal_events {
            for dk in &e.expedition_dungeon_keys {
                if !c.dungeons.contains_key(dk) {
                    let message = format!("unknown dungeon `{dk}`");
                    self.bad(t, k, "expedition_dungeon_keys", message);
                }
            }
            if let Some(b) = &e.boss_key
                && !c.bosses.contains_key(b)
            {
                self.bad(t, k, "boss_key", format!("unknown boss `{b}`"));
            }
            for task in &e.bounty_tasks {
                if let Some(s) = &task.skill {
                    self.skill(t, k, &format!("bounty_tasks.{}.skill", task.id), s);
                }
            }
            for (i, tier) in e.reward_tiers.iter().enumerate() {
                let path = format!("reward_tiers[{i}].items");
                self.items_of(t, k, &path, tier.items.keys());
                if let Some(p) = &tier.pet_id
                    && !c.pets.contains_key(p)
                {
                    let path = format!("reward_tiers[{i}].pet_id");
                    self.bad(t, k, &path, format!("unknown pet `{p}`"));
                }
            }
            for o in &e.night_market {
                let path = format!("night_market.{}.items", o.id);
                self.items_of(t, k, &path, o.items.keys());
            }
        }
    }

    /// Every table key is `snake_case`, and so is the namespace of a qualified one (`docs/design/content-naming.md`,
    /// rule 1).
    fn naming(&mut self) {
        let c = self.c;
        for (table, key) in c.entry_keys() {
            // A removed entry keeps its origin; only entries that exist are checked.
            // A qualified id (`my_mod:iron_ore`) is checked part by part: namespace and key.
            let snake = key.split(':').all(is_snake_case) && key.matches(':').count() <= 1;
            if c.contains(table, key) && !snake {
                self.bad(table, key, "", "must be snake_case");
            }
            // A pack's own entry under a reserved name (`my_mod:mining`) is legal but easy to mistake for the
            // SDK's: say so, also when the name became reserved after the pack was written.
            if let Some((_, local)) = key.split_once(':')
                && crate::schema::is_reserved(local)
                && c.contains(table, key)
            {
                let message = format!(
                    "shadows the reserved ID `{local}`; a bare `{local}` means the SDK's, so name this entry differently \
                     or write `{local}` to override the shared one"
                );
                self.warn(table, key, "", message);
            }
        }
    }

    fn variables_and_curves(&mut self) {
        let c = self.c;
        for (k, v) in &c.variables {
            if v.doc.trim().is_empty() {
                self.bad(Table::Variables, k, "doc", "must not be empty");
            }
            if let Err(message) = c.resolve_value(k.as_str()) {
                self.bad(Table::Variables, k, "value", message);
            }
        }
        self.clock_variables();
        self.chance_variables();
        self.limit_variables();
        self.switch_variables();
        for (k, curve) in &c.curves {
            if curve.doc.trim().is_empty() {
                self.bad(Table::Curves, k, "doc", "must not be empty");
            }
            let CurveForm::Quadratic { coefficient } = &curve.curve;
            let problem = match coefficient {
                Num::Lit(n) => (!n.is_finite()).then(|| "must be a finite number".to_owned()),
                Num::Var { var } => c.resolve_variable(var.as_str()).err(),
            };
            if let Some(message) = problem {
                self.bad(Table::Curves, k, "curve.quadratic.coefficient", message);
            }
        }
    }

    /// The clock settings count whole ticks and seconds; an efficiency or a cap cannot be negative.
    fn clock_variables(&mut self) {
        for name in ["ticks_per_game_second", "cycle_seconds", "offline_cap"] {
            self.variable_in_range(name, "a whole number from 1", |n| {
                (1.0..=f64::from(u32::MAX)).contains(&n) && n.fract() == 0.0
            });
        }
        self.variable_in_range("blessing_limit", "a whole number from 1", |n| {
            (1.0..=f64::from(u32::MAX)).contains(&n) && n.fract() == 0.0
        });
        self.variable_in_range("offline_efficiency", "0 or more", |n| n >= 0.0);
    }

    /// V56, for the variables: the scale and the shares of the chance rolls.
    fn chance_variables(&mut self) {
        self.variable_in_range("chance_scale", "a whole number from 2 to 2^24", |n| {
            (2.0..=f64::from(1_u32 << 24)).contains(&n) && n.fract() == 0.0
        });
        for name in ["entropy", "chaos_intervention_max"] {
            self.variable_in_range(name, "between 0 and 1", |n| (0.0..=1.0).contains(&n));
        }
        self.variable_in_range(
            "chaos_intervention_max_extra",
            "a whole number from 0",
            |n| (0.0..=f64::from(u32::MAX)).contains(&n) && n.fract() == 0.0,
        );
    }

    /// The inventory and pouch limits and the clock tolerance.
    fn limit_variables(&mut self) {
        for name in [
            "inventory_slots",
            "pouch_stack",
            "clock_skew_tolerance_seconds",
        ] {
            self.variable_in_range(name, "a whole number from 0", |n| {
                (0.0..=f64::from(u32::MAX)).contains(&n) && n.fract() == 0.0
            });
        }
        self.variable_in_range("max_stack", "a whole number from 1 to 2^31 - 1", |n| {
            (1.0..=f64::from(i32::MAX)).contains(&n) && n.fract() == 0.0
        });
        self.variable_in_range("pouch_slots", "a whole number from 1 to 128", |n| {
            (1.0..=128.0).contains(&n) && n.fract() == 0.0
        });
    }

    /// Switches are `bool`, clock kinds are `string`.
    fn switch_variables(&mut self) {
        let c = self.c;
        for name in ["anticheat_enabled", "clock_trust_enabled"] {
            if c.variables.contains_key(name) && c.flag(name).is_none() {
                self.bad(Table::Variables, name, "value", "must be true or false");
            }
        }
        for name in [
            "clock_daily_quests",
            "clock_guild_dailies",
            "clock_weekly_quests",
            "clock_seasonal_bounty_refresh",
            "clock_bounty_refill_cooldown",
            "clock_daily_limits",
            "clock_purchase_limits",
            "clock_event_windows",
        ] {
            if c.variables.contains_key(name) && !matches!(c.text(name), Some("real" | "game")) {
                self.bad(
                    Table::Variables,
                    name,
                    "value",
                    "must be \"real\" or \"game\"",
                );
            }
        }
    }

    /// A defined variable `name` must satisfy `ok`; a missing one is left to the code default.
    fn variable_in_range(&mut self, name: &str, expected: &str, ok: impl Fn(f64) -> bool) {
        if self.c.variables.contains_key(name) && !self.c.variable(name).is_some_and(ok) {
            self.bad(
                Table::Variables,
                name,
                "value",
                format!("must be {expected}"),
            );
        }
    }

    /// V60 (sphere inheritance), V63 (duration), V65 (stacks) and the modifier lists of spheres and effects.
    fn spheres_and_effects(&mut self) {
        let c = self.c;
        for (k, s) in &c.spheres {
            let t = Table::Spheres;
            if s.doc.trim().is_empty() {
                self.bad(t, k, "doc", "must not be empty");
            }
            let mut seen = BTreeSet::new();
            let mut todo: Vec<&SphereId> = s.extends.iter().collect();
            while let Some(parent) = todo.pop() {
                if parent == k {
                    self.bad(t, k, "extends", "a sphere cannot extend itself");
                    break;
                }
                match c.spheres.get(parent) {
                    None => self.bad(t, k, "extends", format!("unknown sphere `{parent}`")),
                    Some(p) if seen.insert(parent) => todo.extend(&p.extends),
                    Some(_) => {}
                }
            }
            self.modifier_list(t, k, "modifiers", &s.modifiers, false);
            self.rules(t, k, &s.rules);
        }
        for (k, e) in &c.effects {
            let t = Table::Effects;
            if e.doc.trim().is_empty() {
                self.bad(t, k, "doc", "must not be empty");
            }
            if matches!(
                e.lasts,
                Lasts::Seconds(0) | Lasts::Minutes(0) | Lasts::Hours(0) | Lasts::Charges(0)
            ) {
                self.bad(t, k, "lasts", "must be positive");
            }
            if (e.refresh == Refresh::Stack) != (e.stack_max >= 1) {
                self.bad(
                    t,
                    k,
                    "stack_max",
                    "is set exactly when `refresh` is `stack`",
                );
            }
            self.modifier_list(t, k, "modifiers", &e.modifiers, false);
            self.rules(t, k, &e.rules);
        }
    }

    fn rules(&mut self, t: Table, key: &(impl AsRef<str> + ?Sized), rules: &[PolicyRule]) {
        for (i, rule) in rules.iter().enumerate() {
            let wrong = rule
                .selector
                .sources
                .values()
                .any(|items| matches!(items, SourceItems::All(star) if star != "*"));
            if wrong {
                let path = format!("rules[{i}].selector.sources");
                self.bad(t, key, &path, "a source takes `\"*\"` or a list of ids");
            }
        }
    }

    /// V17-V19: requirement references, positive cycles, traits.
    fn requirements(&mut self) {
        let c = self.c;
        let gates = crate::gates::gates(c);
        let problems = crate::gates::references(c, &gates)
            .into_iter()
            .chain(crate::gates::cycles(c, &gates))
            .chain(crate::gates::rejected_traits(c));
        for p in problems {
            self.bad(p.table, &p.entry, &p.path, p.message);
        }
    }
}

/// How many of the matched items can be worn together: distinct slots, except that weapons count once per
/// combat style (a loadout has one weapon position per style). An upper bound, used only to reject thresholds
/// that can never be reached.
/// Recipe kinds that make armour lines, and the combat style each must produce.
/// Lower-case ASCII words and digits joined by single underscores.
fn is_snake_case(key: &str) -> bool {
    key.split('_').all(|word| {
        !word.is_empty()
            && word
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    })
}

fn armour_style(kind: &str) -> Option<CombatStyle> {
    match kind {
        "ranged_armour" => Some(CombatStyle::Ranged),
        "magic_armour" => Some(CombatStyle::Magic),
        _ => None,
    }
}

/// Slots a hide or robe piece may occupy.
const ARMOUR_SLOTS: [EquipSlot; 4] = [
    EquipSlot::Head,
    EquipSlot::Body,
    EquipSlot::Legs,
    EquipSlot::Boots,
];

fn worn_together(items: &[&EquipmentData]) -> usize {
    let mut slots = BTreeSet::new();
    let mut styles = BTreeSet::new();
    for e in items {
        if e.slot == EquipSlot::Weapon {
            styles.insert(e.combat_style);
        } else {
            slots.insert(e.slot);
        }
    }
    slots.len() + styles.len()
}
