# Design

## Context

See proposal.md — Why. The current state that shapes the approach:

- `Item` (`components.rs`) is `Copy` and carries only `energy_modifier` and
  `condition`; it does nothing in combat.
- `PlayerCombatant.items` (`battle.rs`) already travels into battle and feeds
  essence scaling (`rules::apply_reward`) and corruption degradation
  (`rules::degrade_items`).
- The pure round loop `resolve_battle` runs, per round: poison ticks → player
  strike → enemy strike → one state tick. `player_strikes` scales each attack
  through `combat::effective_power` (per-mille `scale`).
- `Shield::rebuild(amount)` already exists as the rebuild hook — it restores up
  to `max` and returns the amount actually restored.
- Standing rules: exact integer per-mille math, no floats/RNG; balance constants
  in `balance.rs`; pure functions over plain data with thin ECS wrappers.

## Goals / Non-Goals

**Goals:**
- Wire equipped items into the round loop so a loadout affects combat.
- Add a data-driven trigger model: effects resolve automatically each round,
  optionally gated by a condition.
- Support four effect kinds: shield rebuild, poison application, stat modifiers
  (potency/resistance), attack granting.
- Keep the model pure and unit-testable; a battle whose items carry no combat
  effects must resolve identically to today.

**Non-Goals:**
- Item archetypes, equippable slots, set bonuses, weight/pressure (the
  follow-up `itemization` change).
- Abilities as a system distinct from items.
- Condition kinds beyond the minimal set, and cleansing effects.
- New combat math paths — reuse `effective_power`/`scale`.

## Decisions

### 1. Effects live on `Item`; it stops being `Copy`

Add `effects: Vec<ItemEffect>` to `Item`. A `Vec` is not `Copy`, so `Item`
keeps `Clone` and loses `Copy`; call sites iterate by reference or clone.

*Alternatives considered:* a separate effect component keyed by item — rejected,
it decouples an item's identity from its effects and complicates the ECS. A
fixed-size effect array — rejected, too restrictive for the later itemization.

### 2. Passive vs triggered effects, behind one optional condition gate

Each `ItemEffect` carries a `kind` and an optional `Condition`. An effect is
*satisfied* when its condition holds; no condition means always satisfied.

- **Passive kinds** (shape the combatant continuously while satisfied):
  `Potency`, `Resistance`, `GrantAttack`.
- **Triggered kinds** (fire in the round's item phase while satisfied):
  `RebuildShield`, `ApplyPoison`.

`Condition` is a data enum (starting with `ShieldBelow { which, threshold }`),
not a closure, so the model stays pure and testable. The enum is extensible.

*Alternative considered:* closures/functions for conditions — rejected, it
breaks the pure-data model and unit testability.

### 3. Passive effects fold into existing resolution; triggered effects get a round phase

- `GrantAttack` appends to the player's effective loadout, so granted attacks
  fire with the volley and reuse the existing frontmost/carry-over targeting.
- `Potency` stacks with the energy factor through the same per-mille `scale`,
  so there is no new math path.
- `Resistance` adds to the player's effective per-type resistance when incoming
  damage is mitigated.
- `RebuildShield` calls the existing `Shield::rebuild`; `ApplyPoison` calls
  `apply_poison` on the target.

The round order becomes: poison ticks → **item effects** → player strike → enemy
strike → state tick. The item phase runs the triggered effects whose conditions
hold; passive effects need no phase. Triggered effects append to the round log
so the trace stays replayable for a future presentation layer. The ECS side
needs no new system beyond ensuring `PlayerCombatant.items` carries the equipped
items — the pure resolution does the work.

*Alternative considered:* an action economy where using an item costs the
round's action — rejected per the user's passive/automatic choice.

### 4. Effect magnitudes are item data; global tuning stays in `balance.rs`

Per-item values (rebuild amount, potency bonus, poison stats) live on the
effect. `balance.rs` holds only global tuning and caps (e.g. a cap on stacked
potency). All exact integers. Stacking across multiple items is additive.

## Risks / Trade-offs

- `Item` loses `Copy` → call-site churn (clone/reference). → `Item` is game
  data, not hot-path; `Clone` covers it; tests update with the change.
- The round gains a phase → outcomes change for item-bearing players. →
  effect-less items stay inert, so existing battles are unchanged; the new
  behavior is covered by tests.
- Passive potency/resistance touch `effective_power` and mitigation → risk to
  existing combat math. → reuse `scale`; add a test proving effect-less combat
  is bit-identical to before.
- Stacking multiple items could explode. → additive stacking, capped via
  `balance.rs`.

No migration or rollback concern: the change is additive and inert for items
without combat effects.

## Open Questions

- Exact condition kinds beyond `ShieldBelow` (e.g. "target below a Health
  threshold") — safe to add later without changing the approach or tasks.