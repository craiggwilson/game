# Tasks

## 1. Core: the enemy Health slope (crates/game)

- [ ] 1.1 `WAVE_HEALTH_PER_WAVE` 6 → 4 in balance.rs (design decision 3) —
  only after the picker step is measured; one constant, documented comment.
  Wave tests stay green (monotonicity holds); list any constant-asserting
  test adjustments.

## 2. Example: the build-aware auto-picker

- [ ] 2.1 `pick_offer` in `gameplay.rs` scores offers that fit: completes a
  set (offer's `SetId` has one equipped member, threshold two) > extends a
  started set > fits anything; ties keep draw order. Uses `Item.set` +
  `catalog::definition` only — no core change, no new RNG (design decision 2).
- [ ] 2.2 Keep the pack/left-behind routing unchanged; the picker only orders
  offers that already pass the equip check.

## 3. The tuning loop and report

- [ ] 3.1 Iterate per design's "The tuning loop": replay the seed-0x55
  `--fast` arc after each move; stop at the first trajectory inside the
  target band (clear ≥20, defeat 22–30, ≥1 set completed equipped, a
  corruption/Uniqueness beat). Report every constant moved from → to with the
  trajectory at each step (design decision 1, 3).
- [ ] 3.2 Full verification: `cargo test --all` (≥154 green), clippy strict +
  fmt clean, prototype still builds. Do not retune beyond the target band.