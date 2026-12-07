# Tasks

## 1. POC harness (crates/game/examples/gameplay.rs)

- [x] 1.1 Drive a scripted run of encounters through `battle::resolve_battle`,
  replaying each battle's `trace` to the terminal.
- [x] 1.2 Add paced sleeps between strikes and rounds (`STRIKE_PAUSE_MS`,
  `ROUND_PAUSE_MS`) plus a `--fast` flag that skips them.
- [x] 1.3 Carry a `Run` (loadout, essence, lifecycle state) across fights, rebuilding
  the body fresh each battle and folding effective stability into the combat stats.
- [x] 1.4 Drop a scripted item on each victory; equip it via `itemization::can_equip`
  and report the weight against capacity.
- [x] 1.5 Show growth: a per-header strike-power preview, the active affinity, and a
  final loadout/essence summary.
- [x] 1.6 Keep it clippy-clean under the workspace lints (small functions, no
  unwrap/expect/indexing) and `cargo fmt` clean.

## 2. Verification

- [x] 2.1 `cargo run -p game --example gameplay -- --fast` clears all six encounters.
- [x] 2.2 A paced run (no `--fast`) completes cleanly in ~27 s with no panic.
- [x] 2.3 `cargo test` still passes (91) and `cargo clippy --all --all-targets -D
  warnings` is clean (the core is untouched).

## 3. Grounding

- [x] 3.1 Proposal, design (with the decision log), and tasks recorded under this
  change; no spec delta, since the POC changes no core behavior.