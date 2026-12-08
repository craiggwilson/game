# Tasks

## 1. Core: the enemy Health slope (crates/game)

- [x] 1.1 `WAVE_HEALTH_PER_WAVE` 6 → 4 in balance.rs (design decision 3) —
  only after the picker step is measured; one constant, documented comment.
  Wave tests stay green (monotonicity holds); list any constant-asserting
  test adjustments.

## 2. Example: the build-aware auto-picker

- [x] 2.1 `pick_offer` in `gameplay.rs` scores offers that fit: completes a
  set (offer's `SetId` has one equipped member, threshold two) > extends a
  started set > fits anything; ties keep draw order. Uses `Item.set` +
  `catalog::definition` only — no core change, no new RNG (design decision 2).
- [x] 2.2 Keep the pack/left-behind routing unchanged; the picker only orders
  offers that already pass the equip check.

## 3. The tuning loop and report

- [x] 3.1 Iterate per design's "The tuning loop": replay the seed-0x55
  `--fast` arc after each move; stop at the first trajectory inside the
  target band (clear ≥20, defeat 22–30, ≥1 set completed equipped, a
  corruption/Uniqueness beat). Report every constant moved from → to with the
  trajectory at each step (design decision 1, 3).
- [x] 3.2 Full verification: `cargo test --all` (≥154 green), clippy strict +
  fmt clean, prototype still builds. Do not retune beyond the target band.
## Outcome (2026-12-08)

- Picker shipped and tested (4 tests); it never exercises a reorder on seed
  0x55 — every pick is a draw-order tie or the only fit. Kept as correct
  harness behavior for future content.
- `WAVE_HEALTH_PER_WAVE` 6 → 4 is the only constant moved. The 20+ wave band
  proved unreachable (structural: fixed player HP vs scaling enemies, the ×2
  corruption clamp at the wave-12 wall, physical-only enemies); probes and the
  seed-0x56 control are recorded in design decision 1's revision. Craig
  accepted the reachable arc as the target.
