# Tasks

## 1. Core: the reward module (crates/game)

- [x] 1.1 Add a tiny seeded PRNG (in-house, no dependency, documented,
  tested) — the core's first randomness, confined to reward offers.
- [x] 1.2 Define the offer pool: the existing seven items mapped to rarity
  tiers (Common/Uncommon/Rare) plus innate abilities; draw weights and the
  milestone cadence as balance constants.
- [x] 1.3 `offer_rewards(seed, wave_index)` — pure and deterministic: three
  distinct options, ordinary waves drawing Common+Uncommon, milestones drawing
  the fuller pool, some milestones including an innate ability.
- [x] 1.4 Innate abilities: a permanent-grant type (no weight, no condition)
  folded into the existing potency and stability aggregation points alongside
  items.
- [x] 1.5 Tests: determinism (same seed+wave → same offers; variation across
  seeds/waves), distinctness within an offer, milestone tiers, innate fold
  (permanent, weightless, affects potency/stability), chosen-item weight
  check. The existing 100 tests pass untouched.

## 2. Frontends: pick your reward

- [x] 2.1 Text example: replace the scripted roster with offers; show the
  three options and the deterministic auto-pick (first that fits capacity,
  else first); apply innate grants; keep `--fast`; the epilogue reports waves
  cleared and the rewards taken.
- [x] 2.2 Bevy prototype: a reward phase with three offer cards; keys 1/2/3
  pick; speed/pause keys keep working; the epilogue card reports the score.
- [x] 2.3 Fixed run seed per frontend, documented.

## 3. Tuning

- [x] 3.1 Milestones reachable in a typical run (wave 5 and wave 10); offer
  quality legible; the corruption arc (charm/stability answers) still intact.
- [x] 3.2 Report: offer distribution, milestone beats, innate grants taken,
  run length versus the ten-wave baseline.

## 4. Verification

- [x] 4.1 `cargo test` passes: the existing 100 untouched, plus new tests.
- [x] 4.2 `cargo clippy --all --all-targets -- -D warnings` and
  `cargo fmt --all -- --check` clean.
- [x] 4.3 `cargo run -p game --example gameplay -- --fast` shows a choice at
  every victory and milestone tiers at wave 5/10; `cargo run -p bevy_prototype`
  plays the reward phase without panicking.

## 5. Grounding

- [x] 5.1 Proposal, spec delta, design with the decision log, and tasks
  recorded under this change.