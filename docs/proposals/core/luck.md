# Proposal: Luck and anti-luck of entities and territories

- **Decision:** accepted (2026-12-10, design decided while grilling the Phase 3 open questions; numbers open)
- **Fidelity:** reinterpreted (Android has no luck; it replaces nothing and is neutral while every luck value is 0)
- **Reference:** IdleFantasy-android @ `acb5e303`
- **Owns:** the luck and anti-luck of entities (the player, enemies) and territories (dungeons, the tower, blessed areas), how two sides of
  a roll are compared, how luck changes a chance, a random quantity and a critical hit, and the switches that turn luck off. Chances,
  entropy, chaos intervention and the `Rolls` helpers are [`core/entropy`](entropy.md); modifiers and their sources are `core/modifiers`;
  spheres, effects and Requirement conditions are [`core/spheres-and-effects`](spheres-and-effects.md).
- **Scope of Phase 3:** only the reservation (the modifier kinds `Luck` and `AntiLuck`, the `favours` field on rolls). The mechanics are
  built with the simulators (Phase 4) and the combat proposals.

## Origin

- **Source:** no Android original. The rolls luck acts on are listed in [`core/entropy`](entropy.md) (Origin): hit rolls and damage ranges
  `app/src/main/kotlin/com/fantasyidler/simulator/CombatSimulator.kt:202-220,259`, the spawn pick `:122,247`, drops `:235-240`, the pet
  battle crit `app/src/main/kotlin/com/fantasyidler/simulator/PetBattle.kt:304-315`.
- **Kind:** n/a — new game mechanic requested by the authors.
- **Purpose:** give the player, enemies and places a stat that tilts chance rolls toward or against them, and a counter-stat
  (anti-luck) that limits how much luck matters, so authors can tune how chaotic the game feels.
- **Behaviour / Inputs / State / Callers / Platform coupling:** n/a — Android rolls every chance unmodified.

## Proposal

- **Target:** `if-content` (modifier kinds `Luck`, `AntiLuck`; variables; the `favours` field of a roll declaration) and `if-core`
  (`rng/luck.rs` next to `rng/rolls.rs` of `core/entropy`), behind the Cargo feature `luck` (default on).
- **Replaces:** nothing in Android. With luck 0 everywhere (the default content) results are identical to a build without luck.
- **Shape:**

```rust
// if-content: schema/modifiers.rs  new kinds (reserved in Phase 3)
//   Luck      add/mul, signed; on any entity or territory
//   AntiLuck  add, >= 0; on any entity or territory

// if-core: rng/luck.rs (feature "luck")
/// Who a roll compares, decided per roll type (table below). `Side` resolves to the luck and anti-luck of one entity or territory.
pub enum Side { Player, Enemy(EnemyRef), Territory(TerritoryRef) }
/// Whom success of a roll favours: the roll declares it, luck of that side raises the chance.
pub enum Favours { First, Second }
pub struct LuckVars {
    pub luck_max: u32,          // variable: clamps each side and the net to ±luck_max
    pub antiluck_base: Ratio,   // variable in [0, 1]: effective = net × base^anti_luck
    pub crit_floor: bool,       // variable: a critical never does less than a normal hit (see Critical hits)
    pub enabled: bool,          // variable: runtime switch; the Cargo feature removes the code
}
pub struct NetLuck(i32);        // already clamped and damped; 0 = no effect
pub fn net_luck(first: &SideStats, second: &SideStats, vars: &LuckVars) -> NetLuck { todo!() }
/// Strength is a variable per roll type (hit, crit, drop, spawn, gather, loot).
pub fn tilt(chance: Chance, net: NetLuck, strength: Ratio, vars: &LuckVars, scale: ChanceScale) -> Chance { todo!() }
pub fn loot_adjust(qty: u64, net: NetLuck, rolls: &mut Rolls<'_, impl Rng>, vars: &LuckVars) -> u64 { todo!() }
pub fn crit_damage(base: u64, crit_multiplier: Ratio, net: NetLuck, rolls: &mut Rolls<'_, impl Rng>, vars: &LuckVars) -> u64 { todo!() }
```

- **Engine integration:**
  - **Sources of luck.** Every entity sums its own luck and anti-luck through the modifier stack: the player from gear, religion,
    blessings, effects and the spheres it is in; an enemy from its own stats, gear, religion and modifiers. A territory (dungeon, tower,
    blessed area) has its own luck, which drives what it spawns. A territory's modifiers each name their target (itself, the player, the
    enemies in it) and may carry a Requirement condition, for example "only players with this blessing"; this reuses sphere modifiers and
    Requirement leaves.
  - **Which two sides a roll compares** (decided 2026-12-10):

    | Roll | First side | Second side |
    |---|---|---|
    | Spawn count, reinforcements, reinforcement health and strength | territory | player |
    | Hit, critical | attacker | defender |
    | Drops | player | enemy |
    | Gathering | player | place (territory) |

  - **Net luck.** `net = clamp(clamp(first) - clamp(second))`, each clamp to `±luck_max` (one global variable, the same for both sides).
    Positive net favours the first side.
  - **Anti-luck.** `effective = net × antiluck_base ^ (anti_luck_first + anti_luck_second)`, `antiluck_base` in `[0, 1]`. Anti-luck from
    both sides adds up, never flips the sign, and is applied **once** here; no later formula damps it again. Integer power by squaring on
    a fixed-point ratio (no `pow` on floats).
  - **A chance.** `p' = clamp(p × (1 + effective / luck_max × strength), 0, S)` where `strength` is a variable per roll type and the
    sign follows the roll's `favours`. Exact 0 and `S` stay fixed (as entropy). Order: entropy blend first, then luck.
  - **Random loot.** After the rounding roll of `core/entropy` (which stays exempt), one luck roll on the final quantity: its chance grows
    with `|effective|`; on success positive luck adds a share and negative luck removes a share, up to all of it. Only random loot; never
    guaranteed drops, quest rewards or crafted output.
  - **Critical hits.** `damage = base × crit_multiplier + base × r × antiluck_factor`, where `r` is drawn from `0..range` for positive
    luck and `-range..0` for negative luck and `range` grows with `|net|`. With `crit_floor = true` a critical never does less than a
    normal hit. *The floor is a bool on purpose: both behaviours are valid designs; it may be fixed to one option later or stay
    configurable.*
  - **Reinforcements.** Luck can add reinforcements and scale their health and strength; reinforcements from luck and from chaos
    intervention share one cap per encounter (`core/entropy`).
  - **Chaos intervention is separate.** It stays neutral, driven by entropy only; luck and anti-luck do not touch it.
- **Content:** variables `luck_enabled` (true), `luck_max`, `antiluck_base`, `crit_floor`, one `luck_strength_<roll>` per roll type; the
  kinds `luck` and `anti_luck` on items, enemies, territories and other mechanics. All values start at 0 / neutral, so shipped content
  behaves as today.
- **Determinism & time:** rolls come from the session stream of `core/entropy`. With luck 0 (or switched off) no extra `Rng` draw is made,
  so a build without the `luck` feature and a build with luck at 0 replay identically. Offline closed-form settlement uses the expected
  value of luck (`core/game-clock`).
- **Text:** `modifier_kind_luck`, `modifier_kind_anti_luck`.
- **Persistence:** none; luck is derived from the modifier stack.
- **Deviations:** luck is new; with every luck value 0 there is no player-visible change.
- **Alternatives:** a single global luck stat on the player only (rejected: enemies and territories need their own); luck acting on chaos
  intervention (rejected: chaos stays neutral).
- **Parity tests:** (a) all luck 0 gives results identical to the build without the `luck` feature (same stream position); (b)
  `antiluck_base = 0` with any anti-luck gives no luck effect; (c) a chance of 0 or 1.0 is unchanged at any luck; (d) net is clamped to
  `±luck_max`; (e) `crit_floor = true` never yields less than a normal hit; (f) guaranteed drops are never changed by the loot roll.

## Open questions

- **Numbers:** `luck_max`, `antiluck_base`, the strength per roll type, the trigger and share of the loot roll, the crit `range` curve.
  Decided by: authors, after playtesting.
- **Which rolls enemy luck reaches first** (spawn, hit, damage, drops) is fixed with the combat proposals.
- **Territory model:** whether territories are spheres (realm-like) or their own table. Decided with the dungeon proposals.

## Decision log

- `2026-12-10` — accepted: design decided by the authors while grilling the Phase 3 open questions (desktop `docs/sdk/open-decisions.md`,
  Q14b, Q19-Q27). Phase 3 reserves only the kinds and the `favours` field.
- `2026-12-10` — Phase 3 reserved the kinds `Luck` and `AntiLuck`, the `favours` field (`ChanceRoll`) and the Cargo feature
  `luck`. No mechanics.
