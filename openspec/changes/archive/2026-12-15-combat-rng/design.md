# Design

> **Revision 1 (2026-12-12, Craig):** the mechanics are symmetric — almost
> anything that can happen to enemies can happen to the player (the player
> can be stunned; enemies roll crit, dodge, and counter too); crits apply to
> physical strikes only ("magic is magic — it hits and is blunted by
> resistance"); luck is uncapped ("if a player wants to stack luck and
> exploit it, then let it be done"); item percentages are flagged as likely
> too high, to be dealt with in the balance lane. D3–D8, D10, and D13 carry
> the revision; the rest stands.

> **Revision 2 (apply phase, 2026-12-15):** three decisions recorded from
> the implementation and review passes — D14 (innate poison rides attack
> execution), D15 (Craig sanctions a modest non-zero `ENEMY_CHANCES`
> placeholder profile so the symmetric mechanics are live in shipped play;
> the balance lane owns the numbers), and the counter player-death tail
> routing to `Position::Close` (a felled player cannot be revived by the
> auto-drink policy on that path; the pre-existing poison-death-revives
> hole in the potion policy stays out of scope, recorded for a later
> change).

## Context

See proposal.md — Why. The constraints that shape the approach:

- The core is pure data: battles resolve through pure functions over plain
  data, and `Battle::step` / `resolve_round` / `resolve` must produce the
  same trace at every granularity (`incremental-battle-stepping`, D1/D3).
- The core already has exactly one randomness source: the splitmix64 `Rng`
  in `reward.rs`, seeded per wave via `offer_seed(run_seed, wave_index)`.
  Wave generation stays RNG-free by design (`wave.rs`).
- The committed arc is a scriptable probe: `cargo run -p game --example
  gameplay -- --fast` with the text example's fixed `RUN_SEED = 0x55`,
  documented as clearing 17 waves and falling at 18.
- `prototype-playable-ui` (the UI lane) is complete and committed; its
  `playback.rs` matches `StepEvent` exhaustively and calls
  `reward::offer_rewards(RUN_SEED, wave_index, &[])` in `run.rs`. Edits
  there are additive lockstep slices, flagged for coordination.
- The instant `combat::resolve_combat` primitive and `examples/sim.rs` stay
  usable as-is.

## Goals / Non-Goals

**Goals:**

- One seeded randomness source for the whole core; combat variance that is
  reproducible from a seed.
- The four combat chance mechanics (crit, dodge, stun, counter) plus luck
  feeding offer generation, each reachable in play through a catalog item.
- The round trace stays self-contained: every new exchange is recorded with
  its actors.
- The text example's probe keeps working — re-baselined, not broken.

**Non-Goals:**

- Balance tuning beyond what keeps the arc a meaningful attrition test
  (the deferred Phase 4 lane) — including whether enemy chances should scale
  with wave depth (v1: a fixed base profile) and the chance-item percentages,
  which Craig flagged as likely too high.
- Luck touching essence or drop rates (answered: no — the spec says so).
- Any change to wave generation (stays RNG-free).
- A seeded `rand` crate dependency (the tiny PRNG stays; the reward.rs doc
  already anticipates a future swap into the same pure-function shape).

## Decisions

All decisions are **vetoable** — Craig, flag any you reject at review.

### D1 — A shared `rng.rs` module

Move `Rng`, `mix64`, and `SPLITMIX_GOLDEN` out of `reward.rs` into
`crates/game/src/rng.rs` — the single source of truth for the core's
randomness — and add the chance roll:

```rust
/// Rolls against a per-mille chance: true when the draw lands under it.
pub fn roll(&mut self, permille: i32) -> bool
```

`reward.rs` keeps `offer_seed` and its exact draw order, so the offer stream
is bit-identical to today for the same seed and wave. Alternatives: keep
`Rng` in `reward.rs` and import it from `battle.rs` (rejected: the module
doc says "confined to reward offers", and combat importing reward's private
machinery inverts the dependency); a `rand` crate dependency (rejected: no
dependency for a few lines, and the house PRNG is already seeded and
tested).

### D2 — Battles carry a seed; `Battle::new` keeps its signature

`Battle` gains a private `rng: Rng` field. A new
`Battle::new_with_seed(player, entries, seed)` seeds it; `Battle::new`
delegates with a documented canonical default seed of `0`, so `sim.rs` and
the prototype keep compiling untouched. `rng.rs` also gains the combat seed
derivation, mirroring `offer_seed`'s mix:

```rust
/// The deterministic per-battle seed: the run seed mixed with the wave
/// index, the same shape as the offer seed.
pub const fn battle_seed(run_seed: u64, wave_index: i32) -> u64
```

The text example seeds each fight with `rng::battle_seed(RUN_SEED, index)`.
Alternative: change `Battle::new`'s signature and update the ~8 call sites
in lockstep (rejected while the UI lane is in flight: the additive form
costs one extra constructor and keeps `prototype/playback.rs` compiling
untouched until its lockstep task lands).

### D3 — A `Chances` profile folded like resistances

New struct in `battle.rs` beside `Resistances`, and a `chances: Chances`
field on the shared `BattleCombatant` shape (Default zero) — the same
placement resistances take, so both sides carry one:

```rust
pub struct Chances {
    pub crit_chance: i32,   // per-mille, rolled per physical strike
    pub crit_damage: i32,   // per-mille bonus added to 1000 on a crit
    pub dodge: i32,         // per-mille, rolled per incoming strike
    pub stun_chance: i32,   // per-mille, rolled per landed strike
    pub counter_chance: i32,// per-mille, rolled per landed incoming strike
    pub luck: i32,          // per-mille, feeds offer weights (D8)
}
```

`Battle::new` fills the profile the way it fills resistances: the player's
folds from `player.items.iter().chain(&player.pack)` via a new
`items::apply_chances` (the pack is a safe carry: its effects fold, per
`backpack` D4), and every enemy's copies `balance::ENEMY_CHANCES` — a fixed
base profile constant, the same at every wave, since wave generation stays a
pure function of the wave index (scaling enemy chances with depth is a
balance-lane question). A new `items::chances` aggregation helper mirrors
`potency_bonus`. Alternatives:
fields on `CharacterStats` (rejected: stats are the energy signature that
drives corruption; chances are loadout-granted combat knobs, and the
resistance precedent folds into the combatant, not the stats); equipped-only
fold (rejected: resistances and potency fold the pack too — one rule).

### D4 — Fixed roll order, rolled unconditionally, both sides

Per strike — a volley attack or an enemy strike alike — the stream is
consumed in a fixed order given the battle state:

1. **Defender's dodge slot.** On a fire the strike is nullified and nothing
   further rolls for it.
2. **Attacker's crit slot** — only when the strike's damage type is
   Physical (D5). On a fire the damage is scaled.
3. **Attacker's stun slot.** On a fire the defender is stunned.
4. **Defender's counter slot.** On a fire the counter strike resolves —
   plain, rolling nothing (D7).

Every slot that rolls does so even at zero chance — a zero chance never
fires, and uniform consumption keeps "the same battle rolls the same stream"
trivially true regardless of loadout. Alternative: roll only when chance > 0
(also deterministic; rejected for the simpler uniform rule and because tests
then cannot distinguish "rolled and missed" from "skipped" without extra
assertions).

### D5 — Crits are physical-only and scale power before mitigation, capped

Crit slots exist only for Physical strikes: solar and lunar damage never
crit — Craig: "magic is magic — it hits and is blunted by resistance" — and
poison ticks are not strikes at all. On a physical crit, the attacker's
existing power computation is scaled before `apply_damage`: the player's via
the volley's effective-potency fold (item/innate/affinity/set/buff), the
enemy's via the raw potency it strikes with:

```
power = (power * (1000 + crit_damage) + 500) / 1000   // house rounding
```

so resistance, shield, and Health apply to the crit-scaled power exactly as
they apply to a plain hit. `balance::MAX_CRIT_DAMAGE_PERMILLES = 500` caps
the bonus (the same ceiling potency enjoys), so stacking cannot run away.
Alternative: add a flat bonus after mitigation (rejected: bypasses the
resistance/shield model the whole combat layer is built on).

### D6 — Stun is a consumed flag on the shared combatant shape

`BattleCombatant` gains a `stunned: bool` field — the shared shape both
sides already use for resistances, so the player and every enemy carry one.
A stun roll sets the flag and records the exchange immediately (the stun
happens when it lands, not when it is consumed). The next phase skips the
stunned combatant and consumes the flag — the enemy phase skips a stunned
enemy's attacks; the step machine's volley position skips a stunned
player's volley; the skip itself logs nothing, since the absence of the
skipped strikes plus the stun exchange is self-contained. A stun blocks only
the attack phase: poison ticks, item effects, auto-drink, and essence on
defeat are untouched. Re-stunning refreshes the skip (no duration stack).

### D7 — A counter is an ordinary strike, on both sides

On a counter fire, the struck combatant immediately counters the attacker
with one strike, mitigated and shielded like any hit and recorded as an
ordinary `Strike` — no new log shape. The player's counter is built from the
volley plan's first attack — its damage type and raw potency through the
same `effective_power` fold and `item_bonus` the volley uses; an empty
loadout counters with nothing (no strike recorded). An enemy's counter is
its own attacking strike — the same damage type and raw potency the enemy
phase lands. Counters never chain: a counter strike rolls no dodge, crit,
stun, or counter of its own, and a dodged strike never counters. Multiple
enemies striking in one phase each roll their own counter; a counter kill
removes that enemy from the phase's remaining strikes. Alternative: a
dedicated `Counter` event (rejected: a counter *is* a strike — the log
stays honest and the renderer needs no new arm for it).

### D8 — Luck adds to the Rare weight, milestones only

`offer_rewards` gains a `luck_permille: i32` parameter. In the offer pool,
the Rare tier's weight becomes:

```
rare_weight = OFFER_WEIGHT_RARE + luck_permille / LUCK_WEIGHT_DIVISOR
```

with `balance::LUCK_WEIGHT_DIVISOR = 100` and **no cap** — Craig: "if a
player wants to stack luck and exploit it, then let it be done." Stacked
luck can come to dominate milestone offers; that exploit surface is the
player's to take. Ordinary waves offer only Common/Uncommon, so luck is inert
there — the tier structure is untouched (alternative: luck pulls Rare into
ordinary waves — rejected: it would collapse the milestone distinction the
`reward-choice` spec exists to protect). Note: `draw_items` expands the pool
by weight, so luck changes the draw modulus and the whole stream downstream
of it — determinism holds (same inputs, same offers), but offers at
different luck values are not comparable draw-for-draw. Essence is never
touched by luck.

### D9 — Six passive `EffectKind` variants

Tuple variants matching the house style (`Potency`, `Stability`):
`CritChance(i32)`, `CritDamage(i32)`, `Dodge(i32)`, `StunChance(i32)`,
`CounterChance(i32)`, `Luck(i32)`. All are passive: they never fire in the
item phase (`is_triggered` stays false), they fold through
`items::apply_chances` (D3), and the luck one feeds the run layer's offer
call (D8). The `EffectKind` match arms in `items.rs`/`itemization.rs` gain
the variants; the doc comments state the fold.

### D10 — A first catalog batch: one item per mechanic

Six `RewardChoice` builders in `reward.rs` beside the existing item
builders, joining the offer pool — names and values vetoable at review, and
Craig flagged the percentages as likely too high across the board (the
balance lane owns the numbers; the mechanics are what ship):

| Item | Archetype | Rarity | Effect |
|---|---|---|---|
| Wayfinder's Edge | Physical | Uncommon | CritChance +150‰ |
| Sunforge Brand | Magic | Rare | CritDamage +300‰ |
| Wispwind Cloak | Artifact | Common | Dodge +100‰ |
| Thunder Maul | Physical | Uncommon | StunChance +100‰ |
| Thornbed Buckler | Physical | Uncommon | CounterChance +100‰ |
| Lunar Coin | Artifact | Common | Luck +100‰ |

### D11 — The committed arc is re-baselined, not seed-shopped

Combat RNG shifts the seed-0x55 arc. The task re-runs the `--fast` probe,
records the new fall wave in the `RUN_SEED` doc comment and the change's
verification note, and adjusts wave/balance constants only if the fall
point degrades the attrition test (fewer than ~10 waves). Seed-shopping for
a seed that reproduces 17/18 is rejected: the arc's beats (corruption at 5,
Uniqueness at 7, the Elixir at 12...) shift anyway, and overfitting one
seed teaches nothing. The run must still end — unbounded wave scaling is
structural.

### D12 — The instant primitive stays RNG-free

`combat::resolve_combat` keeps its exact behavior; its doc gains one line
pointing at `combat-chances` for the round model. `sim.rs` is untouched.
Alternative: thread a seed through it too (rejected: it is the degenerate
1v1 test primitive; two RNG paths for one model is the drift class this
codebase exists to avoid).

### D13 — Log shapes: one flag, two events, counters ride strikes

- `Strike` gains `crit: bool` — additive for every reader; the core
  constructs every `Strike`.
- New `StepEvent::Dodge(Dodge)` and `StepEvent::Stun(Stun)` with small
  payload structs naming the actors (`Dodge { attacker, victim }`,
  `Stun { target }`), mirroring `AutoDrink`/`QueuedDrink`.
- `RoundLog` gains `dodges: Vec<Dodge>` and `stuns: Vec<Stun>` beside
  `strikes`, keeping the per-round trace self-contained.
- Counters need nothing new (D7) — an enemy counter records as a `Strike`
  with the enemy as its source, and `crit` is ever set only on physical
  strikes.

The prototype's exhaustive `StepEvent` match in `playback.rs` breaks on the
new variants — a two-arm lockstep slice lands with the tasks (the UI lane
is complete and committed; the edit is additive). Alternative: flag dodge
and stun on `Strike` instead (rejected: neither is a strike, and a
three-flag `Strike` degrades the self-contained log's honesty for a match
arm saved).

### D14 — Innate poison rides attack execution (rev 2)

A foe's innate poison lands with its last strike, however the strike
landed: a stun-skipped phase means the attack never happened (no poison),
while a dodged strike means it happened but was nullified (the poison
still lands). The governing line is *execution, not impact* — the enemy
acted; whether the action connected is the strike's affair. Vetoable
against the stricter reading of the enemy-entry doc ("poison it applies
to whatever it strikes"), under which a dodged strike would apply nothing.

### D15 — `ENEMY_CHANCES` ships a modest placeholder profile (rev 2, Craig)

Craig sanctioned a non-zero enemy base profile — dodge 40‰, crit chance
40‰ / crit damage 200‰, stun 20‰, counter 20‰ — so the symmetric
mechanics are live in shipped play rather than inert until the balance
lane acts. The numbers are placeholders; the balance lane owns the final
values and re-tunes the arc from the profile's re-baseline.

## Risks / Trade-offs

- [The arc re-baseline shifts the committed story beats] → Record the new
  baseline; the balance-tuning lane (Phase 4's open half) re-tunes from
  there.
- [Prototype lockstep edits touch the UI lane's files] → The lane is
  complete and committed; the edits are two match arms plus seed/luck
  wiring, flagged for coordination in the task notes.
- [Chance mechanics make both sides noisier, loosening the attrition curve]
  → Enemies roll a modest fixed base profile and player chances come from
  scarce items; the probe re-baseline is the guard.
- [Uncapped luck lets a stacked build dominate milestone offers] → Accepted
  by Craig ("let it be done"); offer count and determinism are unaffected.
- [Stun interacting with designation (a designated enemy stunned)] → No
  interaction: designation redirects targeting, stun consumes an attack
  phase; both persist independently (tests pin it).
- [Luck changing the draw modulus makes cross-luck comparisons noisy] →
  Accepted (D8); determinism per input set is the spec'd property.
- [Future changes to roll order silently invalidate committed traces] →
  D4 pins the order in the spec; stream-consumption tests pin it in code.

## Migration Plan

None — no deployment, no save format change (`savegame.json` is untouched;
luck is derived from the loadout, never stored). Rollback is a revert of
the change's commits; the additive constructor keeps old call sites valid
throughout.

## Open Questions

None that defer: the deferrable unknowns (item names/values, the exact
re-baseline numbers) are recorded as vetoable decisions and task notes.