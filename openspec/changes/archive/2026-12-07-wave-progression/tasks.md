# Tasks

## 1. Core: wave generation (crates/game)

- [x] 1.1 Add a pure `wave` module: `generate_wave(index)` builds a formation
  (enemy names, Health, shields, potency, essence) from the index and balance
  constants only — no RNG, no run state.
- [x] 1.2 Add the scaling-curve constants to `balance.rs`; no hard-coded tuning
  inside the generator.
- [x] 1.3 Unit tests: determinism (same index → same wave), monotonic aggregate
  strength, unbounded growth past any finite loadout, deterministic names from a
  fixed pool.

## 2. Frontends: play generated waves

- [x] 2.1 Replace the scripted stage table in the text example with generated
  waves; a run proceeds until a non-victory (defeat or stalemate), then the
  epilogue reports waves cleared and the final loadout. Keep `--fast`.
- [x] 2.2 Wire the Bevy prototype the same way: playback consumes generated
  waves instead of the fixed table; the epilogue card reports the score.
- [x] 2.3 Loot keeps dropping per victory (roster cycles) through the existing
  weight-capacity check; the "too heavy, left behind" path fires once capacity
  fills.

## 3. Tuning

- [x] 3.1 Early waves read like the old opening (lone weak foe, then small
  groups); growth (strike preview) still climbs across the first waves.
- [x] 3.2 A run reaches defeat in a satisfying number of waves; report where
  defeat lands and whether wave pressure or the corruption arc caused it.

## 4. Verification

- [x] 4.1 `cargo test` passes: the existing 91 untouched, plus new wave tests.
- [x] 4.2 `cargo clippy --all --all-targets -- -D warnings` and
  `cargo fmt --all -- --check` clean.
- [x] 4.3 `cargo run -p game --example gameplay -- --fast` reaches a defeat and
  prints the epilogue; `cargo run -p bevy_prototype` plays generated waves
  without panicking.

## 5. Grounding

- [x] 5.1 Proposal, spec delta, design (with the decision log), and tasks
  recorded under this change.