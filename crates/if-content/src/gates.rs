//! Requirement validation (rules V17-V19): references, positive cycles and traits.

use std::collections::{BTreeMap, BTreeSet};

use crate::schema::{COMBAT_GUILDS, SKILLS};
use crate::table::Table;
use crate::{Content, Requirement, Traits};

/// One `requires` of the content: the entry it belongs to and where it sits inside the entry.
pub(crate) struct Gate<'a> {
    pub table: Table,
    pub entry: &'a str,
    pub path: String,
    pub requires: &'a Requirement,
}

/// Every `requires` of the content, in table order.
pub(crate) fn gates<'a>(c: &'a Content) -> Vec<Gate<'a>> {
    let mut out = Vec::new();
    let mut push = |table, entry: &'a str, path: String, requires: &'a Requirement| {
        out.push(Gate {
            table,
            entry,
            path,
            requires,
        });
    };
    macro_rules! entries {
        ($($table:ident => $map:ident),* $(,)?) => {$(
            for (k, e) in &c.$map {
                push(Table::$table, k.as_str(), "requires".to_owned(), &e.requires);
            }
        )*};
    }
    entries!(
        Ores => ores, Trees => trees, Gems => gems, Fish => fish, Logs => logs,
        AgilityCourses => agility_courses, Bones => bones, Runes => runes, Spells => spells,
        Crops => crops, ThievingNpcs => thieving_npcs, Dungeons => dungeons,
        SkillingDungeons => skilling_dungeons, Bosses => bosses, Equipment => equipment, EquipmentSets => equipment_sets,
        SmithingRecipes => smithing_recipes, CookingRecipes => cooking_recipes,
        FletchingRecipes => fletching_recipes, CraftingRecipes => crafting_recipes,
        HerbloreRecipes => herblore_recipes, ConstructionRecipes => construction_recipes,
        Quests => quests, GuildQuests => guild_quests, CarnivalPrizes => carnival_prizes,
    );
    macro_rules! lists {
        ($($table:ident => $list:ident . $id:ident),* $(,)?) => {$(
            for e in &c.$list {
                push(Table::$table, e.$id.as_str(), "requires".to_owned(), &e.requires);
            }
        )*};
    }
    lists!(
        Blessings => blessings.key, DailyQuests => daily_quests.id, WeeklyQuests => weekly_quests.id,
        GuildDailyQuests => guild_daily_quests.id, TradeRoutes => trade_routes.id,
    );
    for (k, b) in &c.town_buildings {
        for (i, t) in b.tiers.iter().enumerate() {
            push(
                Table::TownBuildings,
                k.as_str(),
                format!("tiers[{i}].requires"),
                &t.requires,
            );
        }
    }
    for (cat, category) in &c.marketplace {
        for (k, item) in &category.items {
            push(
                Table::Marketplace,
                cat.as_str(),
                format!("items.{k}.requires"),
                &item.requires,
            );
        }
    }
    for (k, tree) in &c.prestige_trees {
        for path in &tree.paths {
            for n in &path.nodes {
                let at = format!("{}.{}.requires", path.key, n.id);
                push(Table::PrestigeTrees, k.as_str(), at, &n.requires);
            }
        }
    }
    for (i, z) in c.pet_arena.zones.iter().enumerate() {
        push(
            Table::PetArena,
            "",
            format!("zones[{i}].requires"),
            &z.requires,
        );
    }
    for (i, t) in c.pet_arena.trainers.iter().enumerate() {
        push(
            Table::PetArena,
            "",
            format!("trainers[{i}].requires"),
            &t.requires,
        );
    }
    for (k, t) in &c.house_tiles.items {
        push(
            Table::HouseTiles,
            "",
            format!("items.{k}.requires"),
            &t.requires,
        );
    }
    out
}

/// Every `traits` of the content.
pub(crate) fn traits(c: &Content) -> Vec<(Table, &str, &Traits)> {
    let mut out: Vec<(Table, &str, &Traits)> = Vec::new();
    out.extend(
        c.cooking_recipes
            .iter()
            .map(|(k, r)| (Table::CookingRecipes, k.as_str(), &r.traits)),
    );
    out.extend(
        c.equipment
            .iter()
            .map(|(k, e)| (Table::Equipment, k.as_str(), &e.traits)),
    );
    out
}

/// A problem found here, reported through the validator's `bad`.
pub(crate) struct Problem {
    pub table: Table,
    pub entry: String,
    pub path: String,
    pub message: String,
}

/// V17: every leaf refers to something that exists, and thresholds can be met.
pub(crate) fn references(c: &Content, gates: &[Gate<'_>]) -> Vec<Problem> {
    let mut out = Vec::new();
    for g in gates {
        g.requires.visit(&mut |r| {
            let message = match r {
                Requirement::Entry { table, key } if !c.contains(*table, key) => {
                    format!("requires unknown {table} entry `{key}`")
                }
                Requirement::SkillLevel { skill, .. } if !SKILLS.contains(&skill.as_str()) => {
                    format!("requires unknown skill `{skill}`")
                }
                Requirement::GuildLevel { guild, .. }
                    if !SKILLS.contains(&guild.as_str())
                        && !COMBAT_GUILDS.contains(&guild.as_str()) =>
                {
                    format!("requires unknown guild `{guild}`")
                }
                Requirement::AtLeast { n, of } if *n as usize > of.len() => {
                    format!("`at_least {n}` of {} operands can never be met", of.len())
                }
                _ => return,
            };
            out.push(Problem {
                table: g.table,
                entry: g.entry.to_owned(),
                path: g.path.clone(),
                message,
            });
        });
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Polarity {
    Positive,
    Negative,
    /// Under `xor`: an operand both helps and hinders, so it counts as positive.
    Both,
}

impl Polarity {
    fn flip(self) -> Self {
        match self {
            Self::Positive => Self::Negative,
            Self::Negative => Self::Positive,
            Self::Both => Self::Both,
        }
    }
}

/// The entries `r` unlocks positively: `not`, `nand`, `nor` and `at_most` flip polarity (so `not(not(x))` is
/// positive again), `xor` operands count whatever their polarity.
#[allow(clippy::enum_glob_use, reason = "one arm per requirement variant")]
fn positive_refs<'a>(r: &'a Requirement, p: Polarity, out: &mut Vec<(Table, &'a str)>) {
    use Requirement::*;
    let next = match r {
        Entry { table, key } => {
            if p != Polarity::Negative {
                out.push((*table, key));
            }
            return;
        }
        Not(_) | Nand(_) | Nor(_) | AtMost { .. } => p.flip(),
        Xor(_) => Polarity::Both,
        _ => p,
    };
    for o in r.operands() {
        positive_refs(o, next, out);
    }
}

/// V18: no cycle over positive references, across all tables. Each strongly connected group is reported
/// once, at its smallest entry, with one cycle through it.
pub(crate) fn cycles(c: &Content, gates: &[Gate<'_>]) -> Vec<Problem> {
    type Node<'a> = (Table, &'a str);
    let mut edges: BTreeMap<Node<'_>, BTreeSet<Node<'_>>> = BTreeMap::new();
    for g in gates {
        let mut refs = Vec::new();
        positive_refs(g.requires, Polarity::Positive, &mut refs);
        if !refs.is_empty() {
            edges.entry((g.table, g.entry)).or_default().extend(refs);
        }
    }
    let nodes: Vec<Node<'_>> = edges
        .iter()
        .flat_map(|(from, to)| std::iter::once(*from).chain(to.iter().copied()))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let index: BTreeMap<Node<'_>, usize> = nodes.iter().enumerate().map(|(i, n)| (*n, i)).collect();
    let adj: Vec<Vec<usize>> = nodes
        .iter()
        .map(|n| {
            edges
                .get(n)
                .map(|to| to.iter().map(|t| index[t]).collect())
                .unwrap_or_default()
        })
        .collect();

    let mut out = Vec::new();
    for scc in strongly_connected(&adj) {
        let start = scc[0];
        if scc.len() == 1 && !adj[start].contains(&start) {
            continue;
        }
        let members: BTreeSet<usize> = scc.iter().copied().collect();
        let path = cycle_through(start, &adj, &members);
        let describe = |i: usize| {
            let (table, key) = nodes[i];
            let layer = c
                .origin(table, key)
                .map_or("?", |o| c.layers()[o.layer].name.as_str());
            format!("{table}/{key} [{layer}]")
        };
        let chain: Vec<String> = path.iter().map(|&i| describe(i)).collect();
        let (table, key) = nodes[start];
        out.push(Problem {
            table,
            entry: key.to_owned(),
            path: "requires".to_owned(),
            message: format!("requirement cycle: {}", chain.join(" -> ")),
        });
    }
    out
}

/// Tarjan's algorithm; each component sorted ascending, components in discovery order.
fn strongly_connected(adj: &[Vec<usize>]) -> Vec<Vec<usize>> {
    struct State<'a> {
        adj: &'a [Vec<usize>],
        index: Vec<Option<usize>>,
        low: Vec<usize>,
        on_stack: Vec<bool>,
        stack: Vec<usize>,
        next: usize,
        out: Vec<Vec<usize>>,
    }

    fn visit(s: &mut State<'_>, v: usize) {
        s.index[v] = Some(s.next);
        s.low[v] = s.next;
        s.next += 1;
        s.stack.push(v);
        s.on_stack[v] = true;
        for &w in &s.adj[v] {
            match s.index[w] {
                None => {
                    visit(s, w);
                    s.low[v] = s.low[v].min(s.low[w]);
                }
                Some(iw) if s.on_stack[w] => s.low[v] = s.low[v].min(iw),
                Some(_) => {}
            }
        }
        if Some(s.low[v]) == s.index[v] {
            let mut scc = Vec::new();
            while let Some(w) = s.stack.pop() {
                s.on_stack[w] = false;
                scc.push(w);
                if w == v {
                    break;
                }
            }
            scc.sort_unstable();
            s.out.push(scc);
        }
    }

    let n = adj.len();
    let mut s = State {
        adj,
        index: vec![None; n],
        low: vec![0; n],
        on_stack: vec![false; n],
        stack: Vec::new(),
        next: 0,
        out: Vec::new(),
    };
    for v in 0..n {
        if s.index[v].is_none() {
            visit(&mut s, v);
        }
    }
    s.out
}

/// A shortest cycle `start -> ... -> start` inside `members` (breadth first).
fn cycle_through(start: usize, adj: &[Vec<usize>], members: &BTreeSet<usize>) -> Vec<usize> {
    let mut parent: BTreeMap<usize, usize> = BTreeMap::new();
    let mut queue = std::collections::VecDeque::from([start]);
    while let Some(v) = queue.pop_front() {
        for &w in &adj[v] {
            if w == start {
                let mut path = vec![v];
                let mut at = v;
                while at != start {
                    at = parent[&at];
                    path.push(at);
                }
                path.reverse();
                path.push(start);
                return path;
            }
            if members.contains(&w) && !parent.contains_key(&w) && w != start {
                parent.insert(w, v);
                queue.push_back(w);
            }
        }
    }
    vec![start, start]
}

/// V19: every trait tag is known and has its parameters.
pub(crate) fn rejected_traits(c: &Content) -> Vec<Problem> {
    traits(c)
        .into_iter()
        .flat_map(|(table, entry, t)| {
            t.rejected.iter().map(move |r| Problem {
                table,
                entry: entry.to_owned(),
                path: format!("traits.{}", r.tag),
                message: r.reason.clone(),
            })
        })
        .collect()
}
