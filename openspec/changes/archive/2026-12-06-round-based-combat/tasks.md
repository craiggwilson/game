# Tasks

## 1. Combat Data Model & Balance

- [x] 1.1 Extend the combat data model: per-combatant Health, physical shield, magical shield, potency, damage-type profile (attack type + per-type resistance/immunity), poison status, round counter, battle result — plus per-enemy stat table entries (potency, shields, Health, resistances, attack type, innate abilities, essence reward) — as plain data in `crates/game`; add shield/Health/resistance/poison/essence constants to `balance.rs`; verify `cargo check` and `cargo clippy --all -- --no-deps` pass.

## 2. Damage & Shield Resolution

- [x] 2.1 Implement pure damage resolution: type-to-shield mapping (physical→physical shield, solar/lunar→magical shield), shield depletion floored at zero, overflow into Health, per-type resistance/immunity applied; unit-test each mapping plus immunity and resistance cases; verify `cargo test -p game` passes.
- [x] 2.2 Implement poison as a DoT status (bypasses shields, ticks Health each round, cleansable) with unit tests; verify `cargo test -p game` passes.

## 3. Round Loop

- [x] 3.1 Implement the pure round loop (poison ticks → player strikes frontmost enemy → all survivors strike the player → energy/state tick; elimination at Health ≤ 0; per-enemy essence granted on defeat; victory/defeat) with unit tests covering victory, defeat, multi-enemy formation, mid-battle essence/signature shift (including a corruption trigger), and corruption applying per round; verify `cargo test -p game` passes.

## 4. ECS Integration

- [x] 4.1 Wire thin ECS systems + `GamePlugin` integration driving the round loop over components (Health, PhysicalShield, MagicalShield, poison status), with ECS integration tests; verify `cargo test -p game` passes.

## 5. Simulation & Documentation

- [x] 5.1 Extend the headless simulation harness to run a 1-vs-N battle and print round-by-round progression (Health, both shields, energy, state, damage per exchange), and verify it runs via `cargo run -p game --example sim`.
- [x] 5.2 Update `openspec/brainstorming/mechanics_and_lore.md` with the two-shield model, damage types, and new balance constants, and verify it matches the implemented `balance` module.

## 6. Review Refinements

- [x] 6.1 Considered dropping the magical shield, then restored the two-shield model after review: solar/lunar damage chews the magical shield (overflow carries into Health), poison still bypasses both; `magical_shield` and `BATTLE_START_MAGICAL_SHIELD` are back in the data model and `balance.rs`; unit tests and the sim updated; verify `cargo test -p game` and `cargo run -p game --example sim` pass.
- [x] 6.2 Formalize negative resistance as vulnerability: a negative `Resistant` value amplifies that type's damage; document it on `DamageResponse` and add a unit test; verify `cargo test -p game` passes.
- [x] 6.3 Move combatant-intrinsic free functions onto their types (`apply_damage`/`apply_poison`/`tick_poison`/`cleanse` onto `BattleCombatant`, `rebuild_shield` onto `Shield`) with no behavior change; keep `resolve_battle` and the round pipeline as free functions; verify `cargo test -p game` passes.
- [x] 6.4 Update `openspec/brainstorming/mechanics_and_lore.md` for the two-shield model and vulnerability.

## Workflow follow-up

- Open Questions resolved (reward timing, enemy variety, poison application) — recorded in design.md.
- Archive this change once all tasks are complete and the simulation output has been reviewed.