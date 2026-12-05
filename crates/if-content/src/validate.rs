//! Cross-reference validation: every key one file uses to point at another must resolve.

use std::collections::BTreeSet;

use crate::schema::*;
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
    fn bad(&mut self, file: impl Into<String>, key: impl Into<String>, message: impl Into<String>) {
        self.issues.push(ValidationIssue {
            file: file.into(),
            key: key.into(),
            message: message.into(),
        });
    }

    fn item(&mut self, file: &str, key: &str, item: &str) {
        if !self.items.contains(item) {
            self.bad(file, key, format!("unknown item `{item}`"));
        }
    }

    fn skill(&mut self, file: &str, key: &str, skill: &str) {
        self.skill_or(file, key, skill, &[]);
    }

    /// A skill key, or one of the `extra` context-specific pseudo values.
    fn skill_or(&mut self, file: &str, key: &str, skill: &str, extra: &[&str]) {
        if !SKILLS.contains(&skill) && !extra.contains(&skill) {
            self.bad(file, key, format!("unknown skill `{skill}`"));
        }
    }

    fn items_of<'m>(&mut self, file: &str, key: &str, map: impl IntoIterator<Item = &'m String>) {
        for item in map {
            self.item(file, &format!("{key}.{item}"), item);
        }
    }

    fn skills_of<'m>(&mut self, file: &str, key: &str, map: impl IntoIterator<Item = &'m String>) {
        self.skills_of_or(file, key, map, &[]);
    }

    fn skills_of_or<'m>(
        &mut self,
        file: &str,
        key: &str,
        map: impl IntoIterator<Item = &'m String>,
        extra: &[&str],
    ) {
        for skill in map {
            self.skill_or(file, &format!("{key}.{skill}"), skill, extra);
        }
    }

    fn skills_and_gathering(&mut self) {
        let c = self.c;
        for (k, s) in &c.skills {
            let file = format!("skills/{k}.json");
            let Some(g) = &s.gathering else { continue };
            for (lvl, table) in &g.drop_tables {
                for (i, d) in table.iter().enumerate() {
                    self.item(&file, &format!("drop_tables.{lvl}[{i}].item"), &d.item);
                }
            }
        }
        for (k, t) in &c.trees {
            self.item("trees.json", &format!("{k}.log_name"), &t.log_name);
        }
        for (n, npc) in &c.thieving_npcs {
            for (i, l) in npc.loot_table.iter().enumerate() {
                self.item(
                    "thieving_npcs.json",
                    &format!("{n}.loot_table[{i}].item"),
                    &l.item,
                );
            }
        }
        for (k, crop) in &c.crops {
            self.item("crops.json", &format!("{k}.seed_name"), &crop.seed_name);
        }
        for (k, e) in &c.equipment {
            self.skills_of(
                "equipment.json",
                &format!("{k}.requirements"),
                e.requirements.keys(),
            );
            if let Some(s) = &e.cape_skill {
                // Capes also tie to a combat guild, hitpoints (`hp`) or the carnival.
                let extra = [COMBAT_GUILDS, &["hp", "carnival"]].concat();
                self.skill_or("equipment.json", &format!("{k}.cape_skill"), s, &extra);
            }
            if let Some(s) = &e.heirloom_skill {
                self.skill("equipment.json", &format!("{k}.heirloom_skill"), s);
            }
            if let Some(r) = &e.infinite_runes
                && r != "all"
                && !c.runes.contains_key(r)
            {
                self.bad(
                    "equipment.json",
                    format!("{k}.infinite_runes"),
                    format!("unknown rune `{r}`"),
                );
            }
        }
        for (k, s) in &c.spells {
            if !c.runes.contains_key(&s.rune_type) {
                self.bad(
                    "spells.json",
                    format!("{k}.rune_type"),
                    format!("unknown rune `{}`", s.rune_type),
                );
            }
        }
        for (k, t) in &c.slayer_tasks {
            if !c.enemies.contains_key(k) {
                self.bad("slayer_tasks.json", k, "no enemy with this key");
            }
            let _ = t;
        }
    }

    fn recipes(&mut self) {
        let c = self.c;
        for (k, r) in &c.smithing_recipes {
            self.items_of(
                "recipes/smithing.json",
                &format!("{k}.materials"),
                r.materials.keys(),
            );
        }
        for (k, r) in &c.crafting_recipes {
            self.items_of(
                "recipes/crafting.json",
                &format!("{k}.materials"),
                r.materials.keys(),
            );
        }
        for (k, r) in &c.construction_recipes {
            self.items_of(
                "recipes/construction.json",
                &format!("{k}.materials"),
                r.materials.keys(),
            );
        }
        for (k, r) in &c.herblore_recipes {
            self.items_of(
                "recipes/herblore.json",
                &format!("{k}.materials"),
                r.materials.keys(),
            );
        }
        for (k, r) in &c.fletching_recipes {
            self.items_of(
                "recipes/fletching.json",
                &format!("{k}.materials"),
                r.materials.keys(),
            );
            self.skills_of(
                "recipes/fletching.json",
                &format!("{k}.requirements"),
                r.requirements.keys(),
            );
            if &r.item_name != k {
                self.bad(
                    "recipes/fletching.json",
                    format!("{k}.item_name"),
                    format!("`{}` differs from the key", r.item_name),
                );
            }
        }
    }

    fn combat(&mut self) {
        let c = self.c;
        for (k, e) in &c.enemies {
            self.skills_of_or(
                "enemies.json",
                &format!("{k}.xp_drops"),
                e.xp_drops.keys(),
                &[COMBAT_XP],
            );
            for (i, d) in e.drop_table.iter().enumerate() {
                self.item(
                    "enemies.json",
                    &format!("{k}.drop_table[{i}].item"),
                    &d.item,
                );
            }
            for (i, d) in e.always_drops.iter().enumerate() {
                self.item(
                    "enemies.json",
                    &format!("{k}.always_drops[{i}].item"),
                    &d.item,
                );
            }
        }
        for (k, d) in &c.dungeons {
            let file = format!("dungeons/{k}.json");
            for (i, s) in d.enemy_spawns.iter().enumerate() {
                if !c.enemies.contains_key(&s.enemy) {
                    self.bad(
                        &file,
                        format!("enemy_spawns[{i}].enemy"),
                        format!("unknown enemy `{}`", s.enemy),
                    );
                }
            }
            for (i, r) in d.rare_drops.iter().enumerate() {
                self.item(&file, &format!("rare_drops[{i}].item"), &r.item);
            }
            if let Some(ev) = &d.event_key
                && !c.seasonal_events.contains_key(ev)
            {
                self.bad(&file, "event_key", format!("unknown seasonal event `{ev}`"));
            }
        }
        for (k, d) in &c.skilling_dungeons {
            let file = format!("skilling_dungeons/{k}.json");
            self.skill(&file, "skill", &d.skill);
            for (lvl, table) in &d.drop_tables {
                for (i, r) in table.iter().enumerate() {
                    self.item(&file, &format!("drop_tables.{lvl}[{i}].item"), &r.item);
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
                    self.bad(&file, field, format!("unknown dungeon `{dn}`"));
                }
            }
            if (d.note_texts.len() as u32) < d.note_threshold {
                self.bad(
                    &file,
                    "note_texts",
                    "fewer note texts than `note_threshold`",
                );
            }
        }
        for (k, b) in &c.bosses {
            self.skills_of(
                "raid_bosses.json",
                &format!("{k}.xp_rewards"),
                b.xp_rewards.keys(),
            );
            self.items_of(
                "raid_bosses.json",
                &format!("{k}.common_loot.items"),
                b.common_loot.items.keys(),
            );
            for (i, r) in b.rare_drops.iter().enumerate() {
                self.item(
                    "raid_bosses.json",
                    &format!("{k}.rare_drops[{i}].item"),
                    &r.item,
                );
            }
            if let Some(p) = &b.pet
                && !c.pets.contains_key(&p.id)
            {
                self.bad(
                    "raid_bosses.json",
                    format!("{k}.pet.id"),
                    format!("unknown pet `{}`", p.id),
                );
            }
            if let Some(ev) = &b.event_key
                && !c.seasonal_events.contains_key(ev)
            {
                self.bad(
                    "raid_bosses.json",
                    format!("{k}.event_key"),
                    format!("unknown seasonal event `{ev}`"),
                );
            }
        }
    }

    fn quests(&mut self) {
        let c = self.c;
        for (k, q) in &c.quests {
            self.skill_or("quests.json", &format!("{k}.skill"), &q.skill, &[COMBAT_XP]);
            if let Some(p) = &q.requires_previous
                && !c.quests.contains_key(p)
            {
                self.bad(
                    "quests.json",
                    format!("{k}.requires_previous"),
                    format!("unknown quest `{p}`"),
                );
            }
            if let Some(d) = &q.requires_dungeon_unlock
                && !c.dungeons.contains_key(d)
            {
                self.bad(
                    "quests.json",
                    format!("{k}.requires_dungeon_unlock"),
                    format!("unknown dungeon `{d}`"),
                );
            }
            self.items_of(
                "quests.json",
                &format!("{k}.rewards.items"),
                q.rewards.items.keys(),
            );
        }
        for (name, list) in [
            ("daily_quests.json", &c.daily_quests),
            ("weekly_quests.json", &c.weekly_quests),
        ] {
            for q in list {
                self.skill_or(name, &format!("{}.skill", q.id), &q.skill, &[COMBAT_XP]);
            }
        }
        for (k, q) in &c.guild_quests {
            self.items_of(
                "guild_quests.json",
                &format!("{k}.rewards.items"),
                q.rewards.items.keys(),
            );
        }
        for q in &c.guild_daily_quests {
            self.items_of(
                "guild_daily_quests.json",
                &format!("{}.rewards.items", q.id),
                q.rewards.items.keys(),
            );
        }
    }

    fn world(&mut self) {
        let c = self.c;
        for (k, p) in &c.carnival_prizes {
            self.skills_of(
                "carnival_prizes.json",
                &format!("{k}.requirements"),
                p.requirements.keys(),
            );
        }
        for (cat, category) in &c.marketplace {
            self.items_of(
                "marketplace.json",
                &format!("{cat}.items"),
                category.items.keys(),
            );
        }
        for (k, b) in &c.town_buildings {
            for (i, t) in b.tiers.iter().enumerate() {
                self.items_of(
                    "buildings.json",
                    &format!("{k}.tiers[{i}].materials"),
                    t.materials.keys(),
                );
            }
        }
        for (k, t) in &c.house_tiles.items {
            self.items_of(
                "house_tiles.json",
                &format!("items.{k}.materials"),
                t.materials.keys(),
            );
            for (field, target) in [("rotates_to", &t.rotates_to), ("name_key", &t.name_key)] {
                if let Some(target) = target
                    && !c.house_tiles.items.contains_key(target)
                {
                    self.bad(
                        "house_tiles.json",
                        format!("items.{k}.{field}"),
                        format!("unknown house item `{target}`"),
                    );
                }
            }
        }
        for (list, tiers) in [
            ("rooms", &c.house_tiles.rooms),
            ("expansion", &c.house_tiles.expansion),
        ] {
            for (i, t) in tiers.iter().enumerate() {
                self.items_of(
                    "house_tiles.json",
                    &format!("{list}[{i}].materials"),
                    t.materials.keys(),
                );
            }
        }
        for (k, tree) in &c.prestige_trees {
            self.skill("prestige_paths.json", &format!("{k}.skill"), &tree.skill);
        }
        for tree in c.prestige_trees.values() {
            for path in &tree.paths {
                for n in &path.nodes {
                    if let Some(u) = &n.unlock
                        && !self.recipe_exists(u)
                    {
                        self.bad(
                            "prestige_paths.json",
                            format!("{}.{}.{}.unlock", tree.skill, path.key, n.id),
                            format!("unknown recipe `{u}`"),
                        );
                    }
                }
            }
        }
        for (k, p) in &c.pets {
            self.skill_or(
                "pets.json",
                &format!("{k}.boosted_skill"),
                &p.boosted_skill,
                &[COMBAT_XP, "all", "coins"],
            );
        }
        let arena = &c.pet_arena;
        for (zi, z) in arena.zones.iter().enumerate() {
            for cr in &z.creatures {
                if !arena.creatures.contains_key(cr) {
                    self.bad(
                        "pet_arena.json",
                        format!("zones[{zi}].creatures"),
                        format!("unknown creature `{cr}`"),
                    );
                }
            }
            for (i, l) in z.loot.iter().enumerate() {
                self.item(
                    "pet_arena.json",
                    &format!("zones[{zi}].loot[{i}].item"),
                    &l.item,
                );
            }
        }
        for (ti, t) in arena.trainers.iter().enumerate() {
            for cr in &t.team {
                if !arena.creatures.contains_key(cr) {
                    self.bad(
                        "pet_arena.json",
                        format!("trainers[{ti}].team"),
                        format!("unknown creature `{cr}`"),
                    );
                }
            }
            self.items_of(
                "pet_arena.json",
                &format!("trainers[{ti}].reward_items"),
                t.reward_items.keys(),
            );
        }
        self.items_of("pet_arena.json", "treats", arena.treats.keys());
        if let Some(u) = &arena.ultimate {
            if !c.pets.contains_key(&u.pet_drop) {
                self.bad(
                    "pet_arena.json",
                    "ultimate.pet_drop",
                    format!("unknown pet `{}`", u.pet_drop),
                );
            }
            for (i, l) in u.loot.iter().enumerate() {
                self.item(
                    "pet_arena.json",
                    &format!("ultimate.loot[{i}].item"),
                    &l.item,
                );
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
        for (k, e) in &c.seasonal_events {
            let file = "seasonal_events.json";
            for dk in e.expedition_keys() {
                if !c.dungeons.contains_key(dk) {
                    self.bad(
                        file,
                        format!("{k}.expedition_dungeon_key(s)"),
                        format!("unknown dungeon `{dk}`"),
                    );
                }
            }
            if let Some(b) = &e.boss_key
                && !c.bosses.contains_key(b)
            {
                self.bad(file, format!("{k}.boss_key"), format!("unknown boss `{b}`"));
            }
            for t in &e.bounty_tasks {
                if let Some(s) = &t.skill {
                    self.skill(file, &format!("{k}.bounty_tasks.{}.skill", t.id), s);
                }
            }
            for (i, t) in e.reward_tiers.iter().enumerate() {
                self.items_of(
                    file,
                    &format!("{k}.reward_tiers[{i}].items"),
                    t.items.keys(),
                );
                if let Some(p) = &t.pet_id
                    && !c.pets.contains_key(p)
                {
                    self.bad(
                        file,
                        format!("{k}.reward_tiers[{i}].pet_id"),
                        format!("unknown pet `{p}`"),
                    );
                }
            }
            for o in &e.night_market {
                self.items_of(
                    file,
                    &format!("{k}.night_market.{}.items", o.id),
                    o.items.keys(),
                );
            }
        }
    }
}
