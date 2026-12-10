//! Folds the legacy gate fields imported from Android into `requires` and `traits` (ADR 0002: "legacy fields
//! are converted until their domain is restructured"). Runs once on the merged content. The legacy fields stay
//! in the schema as documented inputs; `requires` = `and(explicit requires, converted legacy fields)`.
//!
//! Meaning of each field, as checked by IdleFantasy-android @ `acb5e30` (paths relative to
//! `app/src/main/kotlin/com/fantasyidler/`; every comparison is `level >= required`):
//!
//! - `level_required` of ores (mining), trees (woodcutting), fish (fishing), agility courses (agility),
//!   logs (firemaking), runes (runecrafting), thieving NPCs (thieving): `ui/viewmodel/SkillsViewModel.kt:345-437`,
//!   `repository/QueuedSessionStarter.kt:52-74`. Spells `magic_level_required`: `CombatViewModel.kt:724-725`.
//!   Crops `farming_level_required`: `ui/viewmodel/FarmingViewModel.kt:116-122`.
//! - Recipes `level_required` use the recipe's own skill: `ui/viewmodel/CraftingViewModel.kt:189-196`.
//! - Equipment `requirements` (all must hold): `ui/viewmodel/InventoryViewModel.kt:328-340`.
//! - Daily and weekly templates: `level_required` of `skill`; for `combat` the highest of the six combat skills
//!   (`repository/DailyQuestRepository.kt:96-120`, `repository/WeeklyQuestRepository.kt:113-133`). Android's
//!   top-up when too few templates qualify is selection logic, not part of the gate.
//! - Quests: `requires_previous` = that quest completed (`QuestsViewModel.kt:117-130`,
//!   `QuestRepository.kt:221-223`); `requires_dungeon_unlock` = that dungeon unlocked (`QuestsViewModel.kt:125-128`).
//! - Guild quests `guild_level_required`: `ui/screen/GuildDetailScreen.kt:331`, `GuildRepository.kt:165`.
//! - Trade routes `level_required` and marketplace `mercantile_level_required`: mercantile
//!   (`MercantileViewModel.kt:98-99`, `ui/screen/ShopScreen.kt:206-207`).
//! - Building tiers `construction_level_required`: `repository/TownRepository.kt:209-218`.
//! - Blessings `prayer_level_required`: `repository/ChurchRepository.kt:115-121`.
//! - House items `level_required`: construction (`repository/HouseRepository.kt:641-660`).
//! - Bosses: `combat_level_required` against the combat level, raids exempt (`ui/screen/CombatScreen.kt:582-619`,
//!   `QueuedSessionStarter.kt:53`); `total_level_required` (`CombatViewModel.kt:442`); `requires_dock` = town
//!   building `dock` built (`CombatViewModel.kt:408`); `requires_monument` = Grand Monument complete, tier 5
//!   (`CombatViewModel.kt:407`, `repository/MonumentRepository.kt:72-102`), flag [`MONUMENT_FLAG`];
//!   `requires_story` = main story reached the Kurzul chapter (`data/model/MainStory.kt:227-230`), flag
//!   [`STORY_FLAG`].
//! - Combat dungeons: entry at combat level `recommended_level - 5` (`ui/screen/CombatScreen.kt:1369`, `:595`).
//!   `lore_unlock_only` is not folded: it means "this dungeon itself is unlocked", which is the state the
//!   `entry` leaf of a dungeon already denotes (`CombatScreen.kt:131-132`).
//! - Skilling dungeons: `level_required` of their `skill`; `requires_previous_unlock` = that combat dungeon
//!   unlocked (`ui/viewmodel/ExpeditionsViewModel.kt:86-95`).
//! - Pet arena zones `badges_required`, one badge per defeated trainer (`repository/PetArenaRepository.kt:131`,
//!   `:356`).
//!
//! Not folded because Android never checks them: fletching and carnival `requirements` (`RecipeData.kt:44`,
//! `CarnivalScreen.kt:1061`), guild daily `guild_level_min`/`guild_level_max` (a preferred bracket that widens,
//! `GuildRepository.kt:592-611`). Traits: cooking `healing_value` > 0 is [`Trait::Food`]
//! (`GameDataRepository.kt:348-351`); equipment `two_handed` is [`Trait::TwoHanded`]
//! (`InventoryViewModel.kt:347-363`).

use crate::schema::{EquipmentData, GearModifier, ModifierKind, ModifierValue, SkillId};
use crate::table::Table;
use crate::{Content, Requirement, Trait};

/// Flag set when the Grand Monument is complete (Android `monumentTier >= 5`).
pub const MONUMENT_FLAG: &str = "monument_complete";
/// Flag set when the main story reaches the Kurzul chapter (Android `MainStory.storyBossUnlocked`).
pub const STORY_FLAG: &str = "story_kurzul";
/// Android lets a player enter a combat dungeon this many levels below its `recommended_level`.
pub const DUNGEON_LEVEL_TOLERANCE: u32 = 5;

/// The combat skills whose highest level counts for `combat` daily and weekly templates.
const COMBAT_SKILLS: [&str; 6] = [
    "attack",
    "strength",
    "defense",
    "ranged",
    "magic",
    "hitpoints",
];

fn skill(skill: &str, level: u32) -> Option<Requirement> {
    (level > 1).then(|| Requirement::SkillLevel {
        skill: SkillId::from(skill),
        level,
    })
}

fn entry(table: Table, key: Option<&impl AsRef<str>>) -> Option<Requirement> {
    key.map(|key| Requirement::Entry {
        table,
        key: key.as_ref().to_owned(),
    })
}

/// `requires = and(requires, legacy...)`.
fn fold(requires: &mut Requirement, legacy: impl IntoIterator<Item = Option<Requirement>>) {
    let legacy: Vec<Requirement> = legacy.into_iter().flatten().collect();
    if !legacy.is_empty() {
        *requires = std::mem::take(requires).and(legacy);
    }
}

impl EquipmentData {
    /// Folds the nine legacy `*_efficiency` fields into `modifiers` as skill-scoped `tool_efficiency` entries
    /// (op omitted: the kind's default is `mul`). A heirloom's field is its maximum; its start value is
    /// `heirloom_base.efficiency` (1.0 when the base is absent, as in Android).
    fn fold_efficiency(&mut self) {
        let legacy = [
            ("mining", self.mining_efficiency),
            ("woodcutting", self.woodcutting_efficiency),
            ("fishing", self.fishing_efficiency),
            ("farming", self.farming_efficiency),
            ("smithing", self.smithing_efficiency),
            ("firemaking", self.firemaking_efficiency),
            ("agility", self.agility_efficiency),
            ("cooking", self.cooking_efficiency),
            ("thieving", self.thieving_efficiency),
        ];
        let start = self.heirloom_base.as_ref().map_or(1.0, |b| b.efficiency);
        for (skill, efficiency) in legacy {
            let Some(max) = efficiency else { continue };
            let value = if self.heirloom_skill.is_some() {
                ModifierValue::Scaled {
                    base: f64::from(start),
                    max: f64::from(max),
                }
            } else {
                ModifierValue::Fixed(f64::from(max))
            };
            self.modifiers.push(GearModifier {
                kind: ModifierKind::ToolEfficiency,
                skill: Some(SkillId::from(skill)),
                stat: None,
                op: None,
                value,
            });
        }
    }
}

impl Content {
    #[expect(
        clippy::too_many_lines,
        reason = "one flat list of legacy field folds, one macro call each"
    )]
    pub(crate) fn fold_legacy(&mut self) {
        macro_rules! by_skill {
            ($($map:ident . $field:ident => $skill:literal),* $(,)?) => {$(
                for e in self.$map.values_mut() {
                    fold(&mut e.requires, [skill($skill, e.$field)]);
                }
            )*};
        }
        by_skill!(
            ores.level_required => "mining",
            trees.level_required => "woodcutting",
            fish.level_required => "fishing",
            agility_courses.level_required => "agility",
            logs.level_required => "firemaking",
            runes.level_required => "runecrafting",
            spells.magic_level_required => "magic",
            thieving_npcs.level_required => "thieving",
            crops.farming_level_required => "farming",
            smithing_recipes.level_required => "smithing",
            cooking_recipes.level_required => "cooking",
            fletching_recipes.level_required => "fletching",
            crafting_recipes.level_required => "crafting",
            herblore_recipes.level_required => "herblore",
            construction_recipes.level_required => "construction",
        );
        for r in self.cooking_recipes.values_mut() {
            if r.healing_value > 0 {
                r.traits.add_default(Trait::Food {
                    heals: r.healing_value,
                });
            }
        }
        for e in self.equipment.values_mut() {
            fold(
                &mut e.requires,
                e.requirements.iter().map(|(s, l)| skill(s.as_str(), *l)),
            );
            if e.two_handed {
                e.traits.add_default(Trait::TwoHanded);
            }
            e.fold_efficiency();
        }
        for q in self.daily_quests.iter_mut().chain(&mut self.weekly_quests) {
            let gate = if q.skill == crate::schema::COMBAT_XP {
                (q.level_required > 1).then(|| {
                    Requirement::Or(
                        COMBAT_SKILLS
                            .iter()
                            .filter_map(|s| skill(s, q.level_required))
                            .collect(),
                    )
                })
            } else {
                skill(q.skill.as_str(), q.level_required)
            };
            fold(&mut q.requires, [gate]);
        }
        for q in self.quests.values_mut() {
            fold(
                &mut q.requires,
                [
                    entry(Table::Quests, q.requires_previous.as_ref()),
                    entry(Table::Dungeons, q.requires_dungeon_unlock.as_ref()),
                ],
            );
        }
        for q in self.guild_quests.values_mut() {
            let gate = (q.guild_level_required > 0).then(|| Requirement::GuildLevel {
                guild: q.guild.clone(),
                level: q.guild_level_required,
            });
            fold(&mut q.requires, [gate]);
        }
        for r in &mut self.trade_routes {
            fold(&mut r.requires, [skill("mercantile", r.level_required)]);
        }
        for item in self
            .marketplace
            .values_mut()
            .flat_map(|c| c.items.values_mut())
        {
            let level = item.mercantile_level_required;
            fold(&mut item.requires, [skill("mercantile", level)]);
        }
        for t in self
            .town_buildings
            .values_mut()
            .flat_map(|b| b.tiers.iter_mut())
        {
            let level = t.construction_level_required;
            fold(&mut t.requires, [skill("construction", level)]);
        }
        for b in &mut self.blessings {
            fold(&mut b.requires, [skill("prayer", b.prayer_level_required)]);
        }
        for t in self.house_tiles.items.values_mut() {
            fold(&mut t.requires, [skill("construction", t.level_required)]);
        }
        for b in self.bosses.values_mut() {
            let flag = |set: bool, f: &str| set.then(|| Requirement::Flag(f.to_owned()));
            fold(
                &mut b.requires,
                [
                    (!b.raid && b.combat_level_required > 1)
                        .then_some(Requirement::CombatLevel(b.combat_level_required)),
                    (b.total_level_required > 0)
                        .then_some(Requirement::TotalLevel(b.total_level_required)),
                    b.requires_dock.then(|| Requirement::Entry {
                        table: Table::TownBuildings,
                        key: "dock".to_owned(),
                    }),
                    flag(b.requires_monument, MONUMENT_FLAG),
                    flag(b.requires_story, STORY_FLAG),
                ],
            );
        }
        for d in self.dungeons.values_mut() {
            let level = d.recommended_level.saturating_sub(DUNGEON_LEVEL_TOLERANCE);
            fold(
                &mut d.requires,
                [(level > 1).then_some(Requirement::CombatLevel(level))],
            );
        }
        for d in self.skilling_dungeons.values_mut() {
            fold(
                &mut d.requires,
                [
                    skill(d.skill.as_str(), d.level_required),
                    entry(Table::Dungeons, d.requires_previous_unlock.as_ref()),
                ],
            );
        }
        for z in &mut self.pet_arena.zones {
            if z.badges_required > 0 {
                fold(
                    &mut z.requires,
                    [Some(Requirement::Badges(z.badges_required))],
                );
            }
        }
    }
}
