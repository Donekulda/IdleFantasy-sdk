//! Cross-reference validation: every key one file uses to point at another must resolve.

use std::collections::BTreeSet;

use crate::schema::*;
use crate::table::{Shape, Table};
use crate::{Content, ValidationIssue, ValidationReport};

struct Check<'a> {
    c: &'a Content,
    items: BTreeSet<String>,
    issues: Vec<ValidationIssue>,
}

pub(crate) fn run(c: &Content) -> ValidationReport {
    let mut v = Check {
        c,
        items: item_universe(c),
        issues: Vec::new(),
    };
    v.skills_and_gathering();
    v.recipes();
    v.combat();
    v.quests();
    v.world();
    v.seasonal();
    v.requirements();
    ValidationReport {
        errors: v.issues,
        warnings: Vec::new(),
    }
}

/// Every key an inventory can hold.
fn item_universe(c: &Content) -> BTreeSet<String> {
    let mut s: BTreeSet<String> = UNLISTED_ITEMS.iter().map(|s| (*s).to_owned()).collect();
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
    s.extend(c.smithing_recipes.keys().cloned());
    s.extend(c.fletching_recipes.keys().cloned());
    s.extend(c.crafting_recipes.keys().cloned());
    s.extend(c.construction_recipes.keys().cloned());
    for k in c.herblore_recipes.keys() {
        s.insert(k.clone());
        s.insert(format!("enhanced_{k}"));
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
    /// Reports a problem at `path` inside the entry `entry` of `table`; layer and file come from the
    /// entry's origin. Single-object tables use the empty entry key.
    fn bad(&mut self, table: Table, entry: &str, path: &str, message: impl Into<String>) {
        let c = self.c;
        let (layer, file) = match c.origin(table, entry) {
            Some(o) => (c.layers()[o.layer].name.clone(), o.path.to_string()),
            None => (
                c.layers()
                    .first()
                    .map(|l| l.name.clone())
                    .unwrap_or_default(),
                table.default_file(entry),
            ),
        };
        // Family files hold one entry, so the key is the path inside the file.
        let key = match (table.shape(), entry, path) {
            (Shape::Family(_), _, p) | (_, "", p) => p.to_owned(),
            (_, e, "") => e.to_owned(),
            (_, e, p) => format!("{e}.{p}"),
        };
        self.issues.push(ValidationIssue {
            layer,
            file,
            key,
            message: message.into(),
        });
    }

    fn item(&mut self, table: Table, entry: &str, path: &str, item: &str) {
        if !self.items.contains(item) {
            self.bad(table, entry, path, format!("unknown item `{item}`"));
        }
    }

    fn skill(&mut self, table: Table, entry: &str, path: &str, skill: &str) {
        self.skill_or(table, entry, path, skill, &[]);
    }

    /// A skill key, or one of the `extra` context-specific pseudo values.
    fn skill_or(&mut self, table: Table, entry: &str, path: &str, skill: &str, extra: &[&str]) {
        if !SKILLS.contains(&skill) && !extra.contains(&skill) {
            self.bad(table, entry, path, format!("unknown skill `{skill}`"));
        }
    }

    fn items_of<'m>(
        &mut self,
        table: Table,
        entry: &str,
        path: &str,
        map: impl IntoIterator<Item = &'m String>,
    ) {
        for item in map {
            self.item(table, entry, &format!("{path}.{item}"), item);
        }
    }

    fn skills_of<'m>(
        &mut self,
        table: Table,
        entry: &str,
        path: &str,
        map: impl IntoIterator<Item = &'m String>,
    ) {
        self.skills_of_or(table, entry, path, map, &[]);
    }

    fn skills_of_or<'m>(
        &mut self,
        table: Table,
        entry: &str,
        path: &str,
        map: impl IntoIterator<Item = &'m String>,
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
            if let Some(r) = &e.infinite_runes
                && r != "all"
                && !c.runes.contains_key(r)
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
            if &r.item_name != k {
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
            if (d.note_texts.len() as u32) < d.note_threshold {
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

    fn recipe_exists(&self, key: &str) -> bool {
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
            for dk in e.expedition_keys() {
                if !c.dungeons.contains_key(dk) {
                    let message = format!("unknown dungeon `{dk}`");
                    self.bad(t, k, "expedition_dungeon_key(s)", message);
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
