# Tasks

## 1. Core: the meta layer (crates/game)

- [ ] 1.1 A meta module: `RelicId`/`PerkId` enums with compile-time-anchor
  definitions (relic → item definition + shard cost; perk → innate grant +
  cost), `SaveSlot` plain data (`shards`, `unlocked_relics`,
  `unlocked_perks`), and pure functions: `shards_earned(waves_reached)`,
  spend rules (affordability, owned-once). Balance constants:
  `SHARD_FIRST_DROP` 8, `SHARD_EVERY` 4, relic/perk costs per design
  decisions 5–7.
- [ ] 1.2 Six relic `SetId` variants + `catalog::definition` arms
  (single-item, no bonus) + six relic item definitions per design decision
  5's table (roster-style functions on the existing `forged` pattern; Era 6
  Remedy carries two effects — the catalog's first).
- [ ] 1.3 Offer integration (design decision 10): `offer_rewards` takes the
  unlocked-relic set; unlocked relics join the milestone pool at Rare
  weight; locked relics are never offered; the base 42 are untouched;
  determinism holds over (seed, wave, unlocks).

## 2. Tests

- [ ] 2.1 `shards_earned` at/before/after the first drop and across
  intervals; spend rules (insufficient shards, already-owned); unlocked
  relics appear in milestone offers and never locked ones; identical
  (seed, wave, unlocks) yields identical offers; the perk folds through the
  innate aggregation. The existing 154 tests + example tests stay green —
  list any legitimate adjustments (the `offer_rewards` signature change
  touches callers).

## 3. Text example: the sanctum loop

- [ ] 3.1 `serde` + `serde_json` as dev-dependencies (examples only; the
  core lib stays serde-free). The save slot persists to `savegame.json`:
  loaded at start, saved after each spend and each run end.
- [ ] 3.2 The loop (design decision 11): run → defeat → summary (waves,
  shards earned) → spend menu (balance; buy relics/perks; choose perk;
  start next run) → repeat until quit. The chosen perk is granted at run
  start through the run's innate list (design decision 9). Shard-discovery
  moments display at drop waves.
- [ ] 3.3 The prototype is untouched this change — confirm it still builds.

## 4. Docs

- [ ] 4.1 `brainstorming/game_design.md`: a meta-progression note (shards,
  relics, perks, sanctum loop; characters deferred). `brainstorming/
  rewards.md` §6.3: Artifact Shards move from "parked" to mechanics
  defined by `meta-progression`.