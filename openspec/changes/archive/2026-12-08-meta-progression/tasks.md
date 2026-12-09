# Tasks

## 1. Core: the meta layer (crates/game)

- [x] 1.1 A meta module: `RelicId`/`PerkId` enums with compile-time-anchor
  definitions (relic → item definition + shard cost; perk → innate grant +
  cost), `SaveSlot` plain data (`shards`, `unlocked_relics`,
  `unlocked_perks`), and pure functions: `shards_earned(waves_reached)`,
  spend rules (affordability, owned-once). Balance constants:
  `SHARD_FIRST_DROP` 8, `SHARD_EVERY` 4, relic/perk costs per design
  decisions 5–7.
- [x] 1.2 Six relic `SetId` variants + `catalog::definition` arms
  (single-item, no bonus) + six relic item definitions per design decision
  5's table (roster-style functions on the existing `forged` pattern; Era 6
  Remedy carries two effects — the catalog's first).
- [x] 1.3 Offer integration (design decision 10): `offer_rewards` takes the
  unlocked-relic set; unlocked relics join the milestone pool at Rare
  weight; locked relics are never offered; the base 42 are untouched;
  determinism holds over (seed, wave, unlocks).

## 2. Tests

- [x] 2.1 `shards_earned` at/before/after the first drop and across
  intervals; spend rules (insufficient shards, already-owned); unlocked
  relics appear in milestone offers and never locked ones; identical
  (seed, wave, unlocks) yields identical offers; the perk folds through the
  innate aggregation. The existing 154 tests + example tests stay green —
  list any legitimate adjustments (the `offer_rewards` signature change
  touches callers).

## 3. Text example: the sanctum loop

- [x] 3.1 `serde` + `serde_json` as dev-dependencies (examples only; the
  core lib stays serde-free). The save slot persists to `savegame.json`:
  loaded at start, saved after each spend and each run end.
- [x] 3.2 The loop (design decision 11): run → defeat → summary (waves,
  shards earned) → spend menu (balance; buy relics/perks; choose perk;
  start next run) → repeat until quit. The chosen perk is granted at run
  start through the run's innate list (design decision 9). Shard-discovery
  moments display at drop waves.
- [x] 3.3 The prototype is untouched this change — confirm it still builds.

## 4. Docs

- [x] 4.1 `brainstorming/game_design.md`: a meta-progression note (shards,
  relics, perks, sanctum loop; characters deferred). `brainstorming/
  rewards.md` §6.3: Artifact Shards move from "parked" to mechanics
  defined by `meta-progression`.
## Outcome (2026-12-08)

- Implemented as specced. 170 core tests green (154 baseline + 16 new:
  11 meta, 5 offer-integration) + 4 example picker tests; clippy/fmt clean;
  prototype builds.
- Legitimate test adjustments (task 2.1): `offer_rewards` call sites gained
  `&[]` (signature change); catalog `every_set_has_a_definition` count 12→18.
- The fresh-save arc is byte-identical to the committed trajectory (11 waves,
  defeat w12, Massive Rift + Moonveil Wards) — an empty unlock set leaves the
  offers untouched. The meta loop was exercised end to end: shards earned at
  w8/w12, Dawnmark bought (2) and chosen, run 2 carried it from wave one
  (1 innate, strike ~14 vs base ~13); the save persisted across runs.
- One fix beyond the plan: `.gitignore` had `dist/` replaced by
  `dist/savegame.json` instead of appended — restored `dist/` and added
  `savegame.json`.
