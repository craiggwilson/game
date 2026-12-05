# Tasks

## 1. Core Components & Balance

- [ ] 1.1 Define `SolarEnergy`, `LunarEnergy`, `Stability`, and `UniquenessState` components in `crates/game` with doc comments, and verify `cargo check` and `cargo clippy --all -- --no-deps` pass.
- [ ] 1.2 Implement the energy/stability/uniqueness balance constants and pure threshold functions in a single `balance` module, with unit tests covering threshold crossing and corruption margin; verify `cargo test -p game` passes.

## 2. Energy & Uniqueness Systems

- [ ] 2.1 Implement the energy accumulation system (essence from victories, item energy modifiers) as a pure function plus thin ECS system, with unit tests; verify `cargo test -p game` passes.
- [ ] 2.2 Implement the uniqueness threshold system that transitions `Blank` to `Unique` or `Transformed` based on stability, with unit tests for both outcomes; verify `cargo test -p game` passes.

## 3. Corruption & Combat

- [ ] 3.1 Implement the corruption state machine (enter on stability deficit, exit on recovery, purification via consumable, potency bonus scaled by instability, permanent item degradation while corrupted), with unit tests; verify `cargo test -p game` passes.
- [ ] 3.2 Implement deterministic combat resolution (potency vs defense modified by energy state) and victory rewards, with unit tests covering equal-potency and unstable-energy cases; verify `cargo test -p game` passes.

## 4. Headless Simulation & Documentation

- [ ] 4.1 Add a headless simulation harness (test or example binary) that runs a sequence of battles and prints energy/stability/state progression, and verify it runs via `nix develop --command cargo test -p game` or `cargo run --example sim`.
- [ ] 4.2 Update `openspec/brainstorming/mechanics_and_lore.md` with the finalized mechanics and balance constants, and verify the document matches the implemented `balance` module.

## Workflow follow-up

- Archive this change once all tasks are complete and the simulation output has been reviewed.
