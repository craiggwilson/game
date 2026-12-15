# Proposal

## Why

The 2026-12-07 direction update put RNG in the design — "a game wants genre
commonality and variance — purely deterministic procedural play is not fun" —
and scoped it: reward RNG first, combat RNG deferred. Reward RNG has since
shipped (`reward-choice`: the seeded offer generator), so combat RNG is the
open half. The core's randomness is already seeded and reproducible; what is
missing is the chance mechanics the brainstorm promises — dodge, stun,
counterattack, crit (chance + damage), and luck — and the item lane that makes
them reachable in play.

## What Changes

- **A shared seeded RNG module** (`crates/game/src/rng.rs`): the existing
  splitmix64 `Rng` moves out of `reward.rs` into its own module — the single
  source of truth for the core's randomness — gaining a per-mille chance roll
  used by combat. Offer generation keeps its exact stream (same seed, same
  offers).
- **Seeded combat**: `Battle` carries a seeded RNG stream derived from a
  combat seed; an additive `Battle::new_with_seed` constructor lets the run
  layer seed battles from the run seed, while `Battle::new` keeps its
  signature on a documented default seed (existing callers keep compiling).
  Stepping per exchange, per round, and resolving whole still produce the
  same trace — the stream is consumed in a fixed phase order.
- **Chance mechanics** (new `combat-chances` capability), symmetric on both
  sides: crits scale physical strikes before mitigation ("magic is magic —
  it hits and is blunted by resistance"); dodges nullify strikes; stuns make
  the stunned side skip its next attack phase — the player's volley included;
  counterattacks answer landed strikes. All roll on the battle's seeded
  stream in a fixed order. The player's chances fold from carried items;
  enemies carry a fixed base chance profile from the balance constants, so
  wave generation stays a pure function of the wave index.
- **Chance effects on items**: new passive `EffectKind` variants (crit chance,
  crit damage, dodge, stun chance, counter chance, luck) folded into a
  `Chances` profile the same way resistances are folded, plus a first catalog
  batch — one item per mechanic — so each mechanic is reachable in play.
- **Luck improves reward offers**: the run layer folds the loadout's total
  luck into offer generation, which shifts draw weight toward the Rare tier
  on milestone waves — uncapped; stacking luck is a legitimate exploit.
  **BREAKING** (signature): `offer_rewards` gains a luck
  parameter; its two callers (text example, prototype) update in lockstep.
- **Log and frontends**: the round trace reports crits (a `Strike` flag),
  dodges, stuns, and counters; the text example seeds battles, feeds luck to
  offers, and prints the new exchanges; the prototype gains the matching log
  arms and seed/luck wiring (a lockstep slice of the presentation lane).
- **Committed arc re-baseline**: combat RNG shifts the seed-0x55 arc; the
  `--fast` probe re-runs, the new fall point is recorded, and balance is
  nudged only if the run stops being a meaningful attrition test.

## Capabilities

### New Capabilities

- `combat-chances`: the seeded chance mechanics of the round-based battle —
  crit (physical strikes only), dodge, stun, and counterattack — their roll
  order, their interaction with strikes, shields, and the round phases, and
  where chances come from (the player's loadout fold; the enemies' fixed
  base profile).

### Modified Capabilities

- `round-based-combat`: strike resolution gains chance outcomes (a volley
  attack can crit or stun; an enemy strike can be dodged and answered by a
  counter), the determinism requirement becomes seeded determinism, and the
  incremental-step exchange enumeration gains the new exchange kinds.
- `reward-choice`: offers are generated from the run seed, the wave, the
  unlocked relics, and now the player's luck, which shifts tier weights on
  milestone waves.
- `item-combat`: a new chance-effect requirement — passive item effects that
  fold into the player's chances while equipped or carried.

## Impact

- `crates/game/src/rng.rs` (new), `reward.rs` (Rng moves out; luck
  parameter; the first chance-item batch lands here as `RewardChoice`
  builders beside the existing item builders, not in `catalog.rs`),
  `battle.rs` (seeded stream, `Chances`, mechanics, log shapes), `items.rs`
  (chance aggregation + new `EffectKind` variants), `balance.rs` (chance
  constants + the enemy base profile), `combat.rs` (doc note:
  the instant primitive stays RNG-free), `potions.rs` (one-line
  intra-doc-link fix required by task 1.2's `cargo doc` gate).
- `crates/game/examples/gameplay.rs` (seed wiring, luck, log lines, arc
  re-baseline), `crates/game/examples/sim.rs` (unchanged by the additive
  constructor).
- `prototype/src/run.rs`, `prototype/src/playback.rs`: lockstep slice —
  `offer_rewards` call, battle seeding, log arms for the new exchanges. The
  UI lane (`prototype-playable-ui`) is complete; these are additive edits that
  keep the prototype compiling and faithful.
- No dependency added: the core's randomness stays the tiny seeded PRNG.