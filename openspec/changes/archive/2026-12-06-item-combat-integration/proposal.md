# Proposal

## Why

Round-based combat deliberately left items inert during a fight. Shields never
regenerate on their own (the `shield-defense` spec defers rebuild mechanics to
"the items capability"), the player has no innate poison (the `damage-types`
spec says theirs must come "from an equipped item or ability"), and the current
`Item` only scales essence gains and degrades under corruption. Equipment
therefore cannot express itself in battle and builds have no combat payoff.
This change wires items into the round loop so a loadout actually matters.

## What Changes

- Extend the `Item` model to carry combat effects alongside its existing energy
  modifier and condition.
- Add an automatic trigger model: an item's combat effects fire once per round,
  each optionally gated by a condition. No condition means the effect is always
  on; a condition defers it until the condition holds.
- Add four combat effect kinds:
  - **Shield rebuild** — restore a depleted shield (physical or magical) toward
    its maximum, via the existing `Shield::rebuild` hook.
  - **Poison application** — the player's item-driven poison source, applied to
    a target enemy.
  - **Stat modifiers** — passive potency and/or per-type resistance bonuses
    while the item is equipped.
  - **Attack granting** — add an elemental or poison attack to the player's
    loadout, so granted attacks fire with the round volley.
- Wire the effects into the pure round resolution (`battle.rs`) and the ECS
  battle system (`systems.rs`).
- **Out of scope** (deferred to the follow-up `itemization` change): item
  archetypes (physical/magic/artifact), equippable slots, set bonuses, and
  weight/pressure. This change is the combat integration only.

No breaking changes: effects are additive, and an item with no combat effects
resolves exactly as it does today.

## Capabilities

### New Capabilities
- `item-combat`: How equipped items affect round-based combat — the automatic
  and conditional trigger model, and the shield-rebuild, poison-source,
  stat-modifier, and attack-granting effects.

### Modified Capabilities
- None. `shield-defense` already defers rebuild mechanics to the items
  capability and `damage-types` already specifies item-driven player poison, so
  those requirements are fulfilled rather than changed. `round-based-combat`'s
  round-loop requirements are unchanged; item effects are an additional layer
  owned by `item-combat` and fire within the existing round.

## Impact

- `crates/game/src/components.rs` — `Item` gains combat-effect data.
- `crates/game/src/battle.rs` — round resolution fires item effects;
  `PlayerCombatant.items` drives them.
- `crates/game/src/balance.rs` — new tuning constants (rebuild amount, condition
  thresholds, modifier magnitudes).
- `crates/game/src/systems.rs` — `battle_round_system` drives the effects over
  components.
- Possibly a new `crates/game/src/items.rs` for the effect/trigger model.
- `crates/game/examples/sim.rs` — demonstrate item effects in a battle.
- All balance constants stay in `balance.rs`; effect math stays exact integer
  per-mille with no floats or RNG, per the project's standing rules.