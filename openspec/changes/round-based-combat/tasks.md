# Tasks

## 1. Battle Data Model & Balance

- [ ] 1.1 Define the battle data model (player + enemy formation, per-combatant Health, round counter, battle result) as plain data in `crates/game`, and add battle balance constants (Health values, chip damage) to `balance.rs`; verify `cargo check` and `cargo clippy --all -- --no-deps` pass.

## 2. Per-Round Resolution

- [ ] 2.1 Implement the pure per-round resolution (player strikes the frontmost enemy for the breakthrough margin with the chip floor; all survivors strike the player; eliminate defeated enemies), with unit tests covering breakthrough, chip, and elimination; verify `cargo test -p game` passes.
- [ ] 2.2 Implement the pure battle loop (repeat rounds with a per-round energy/state tick reusing the `rules.rs` transitions until victory/defeat), with unit tests covering victory, defeat, and corruption applying per round; verify `cargo test -p game` passes.

## 3. ECS Integration

- [ ] 3.1 Wire thin ECS systems + `GamePlugin` integration that drive the battle loop over components, with ECS integration tests; verify `cargo test -p game` passes.

## 4. Simulation & Documentation

- [ ] 4.1 Extend the headless simulation harness to run a 1-vs-N battle and print round-by-round progression (Health, energy, state, damage), and verify it runs via `cargo run -p game --example sim`.
- [ ] 4.2 Update `openspec/brainstorming/mechanics_and_lore.md` with the battle loop and new balance constants, and verify it matches the implemented `balance` module.

## Workflow follow-up

- Resolve the Open Questions (damage floor, reward timing, enemy variety) before or during apply.
- Archive this change once all tasks are complete and the simulation output has been reviewed.