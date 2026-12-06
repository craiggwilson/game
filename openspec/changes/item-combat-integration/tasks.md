# Tasks

## 1. Item effect data model

- [ ] 1.1 Create `crates/game/src/items.rs` defining `ShieldKind`, `Condition`
  (starting with `ShieldBelow { which, threshold }`), `EffectKind` (`Potency`,
  `Resistance`, `GrantAttack`, `RebuildShield`, `ApplyPoison`), and
  `ItemEffect { kind, when }`, with a doc comment on every public item;
  re-export from `lib.rs`. Verify: `cargo build` succeeds and clippy's
  `missing_docs` is clean for the new module.
- [ ] 1.2 Add `effects: Vec<ItemEffect>` to `Item` in `components.rs`, keeping
  `Clone` and dropping `Copy`; update the `Item` doc comment to describe combat
  effects. Verify: `cargo build` succeeds and existing `Item::new` / struct
  literals compile (empty `effects` where a caller has none).
- [ ] 1.3 Update every call site broken by losing `Copy` or gaining the field
  (`rules.rs`, `systems.rs` tests, `battle.rs`, `examples/sim.rs`) to use
  references/clones and the new field. Verify: `cargo test` passes with all
  pre-existing tests unchanged in behavior.

## 2. Passive effects

- [ ] 2.1 Fold `GrantAttack` into the player's effective loadout so a granted
  attack fires with the volley and reuses frontmost/carry-over targeting.
  Verify: a unit test where an item grants a solar attack and the volley fires
  it against a physical-immune enemy.
- [ ] 2.2 Fold `Potency` into the player's attack power through the existing
  per-mille `scale`, stacking with the energy factor and capped by a new
  `balance.rs` constant. Verify: a unit test where a potency item raises
  damage with exact integer math and the cap is enforced.
- [ ] 2.3 Fold `Resistance` into the player's effective per-type resistance
  when incoming damage is mitigated. Verify: a unit test where a resistance
  item reduces incoming damage of that type.

## 3. Triggered effects and the round item phase

- [ ] 3.1 Add the item phase to `resolve_battle` (after poison ticks, before
  the player strike) that runs triggered effects whose conditions hold. Verify:
  a unit test where a round fires a triggered effect.
- [ ] 3.2 Implement `RebuildShield` via `Shield::rebuild`, honoring the target
  shield kind and gating it on the `ShieldBelow` condition. Verify: unit tests
  — a rebuild restores a depleted shield, never exceeds max, and is skipped
  when the condition does not hold.
- [ ] 3.3 Implement `ApplyPoison` via `apply_poison` on the target enemy.
  Verify: a unit test where a poison item gives the player a poison source and
  the enemy gains an active poison status.
- [ ] 3.4 Append triggered effects to the round log so the trace stays
  replayable. Verify: a unit test checks the round log records a rebuild or
  poison effect.

## 4. Integration and demo

- [ ] 4.1 Update `examples/sim.rs` to equip a player with items exercising each
  effect kind and print the round trace. Verify: `cargo run --example sim`
  runs and the trace shows the item effects.
- [ ] 4.2 Add an integration test that a player whose items carry no combat
  effects resolves bit-identically to the same battle without those items.
  Verify: the test passes.
- [ ] 4.3 Run the full check suite under `nix develop --command`. Verify:
  `cargo test`, `cargo clippy --all --all-targets -- -D warnings`, and
  `cargo fmt --all -- --check` all pass.

## Workflow follow-up

- Review the implemented change, then archive it once review requirements are
  satisfied (archiving syncs the new `item-combat` capability into `specs/`).
- Verify the archived result.