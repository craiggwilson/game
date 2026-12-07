# Design

## Context

Items today carry `condition`, `effects` (the `item-combat` capability), and
`energy_modifier`. Stability is a fixed `Stability(i32)` component; nothing an
item does moves it. The corruption and uniqueness rules in `rules.rs` consume a
`CharacterStats { solar, lunar, stability }`:

- `signature = solar + lunar`
- `instability = signature − stability` (floored at 0)
- `is_corruption_risk = signature > stability + CORRUPTION_MARGIN`

The systems in `systems.rs` build those stats straight from components and call
`rules::corruption_transition` / `rules::uniqueness_transition`. The brainstorming
vision wants physical gear to anchor stability, magic gear to add pressure, and
weight to gate what fits — none of which exist yet.

Constraints: integer-only per-mille/point math, no floats, no RNG, all numbers as
`balance.rs` constants, pure rules over plain data with thin ECS wrappers.

## Goals / Non-Goals

**Goals:**
- Give each item an archetype that contributes stability, weight, and pressure.
- Gate equipping by a weight capacity that scales with stability.
- Make stability used by the corruption/uniqueness checks the *effective*
  stability (base + equipped modifiers).
- Fold equipped energy pressure into the character's instability.
- Provide a data hook for set-bonus affinities.

**Non-Goals:**
- The concrete item roster, specific affinity effects and their magnitudes,
  unique/legendary tiers, inventory UI, and any change to the corruption
  threshold, control loss, degradation, or purification behavior.

## Decisions

### 1. A new `Archetype` enum on `Item`, profiles in `balance.rs`

Add `ItemArchetype { Physical, Magic, Artifact }` to the `Item` component. Each
archetype's stability modifier, weight, and pressure come from a `balance.rs`
lookup (`archetype_stability`, `archetype_weight`, `archetype_pressure`), not
hard-coded at the use site. Per-item override fields are out of scope: the
archetype *is* the profile. This keeps the roster data-driven and the balance in
one module.

Alternative considered — free per-item stability/weight/pressure fields: rejected
as more surface for the same outcome and it scatters the archetype identity the
vision depends on.

### 2. New pure module `itemization.rs`

All new logic is pure functions over `&[Item]` plus scalars, mirroring `items.rs`
and `rules.rs`:

- `net_stability_modifier(items) -> i32` — sum of archetype stability modifiers.
  May be negative.
- `total_weight(items) -> i32` — sum of archetype weights.
- `total_pressure(items) -> i32` — sum of archetype pressures.
- `weight_capacity(base_stability) -> i32` — capacity scaled by stability from a
  `balance.rs` base and per-point factor.
- `can_equip(items, candidate, base_stability) -> bool` —
  `total_weight(items + candidate) <= weight_capacity(base_stability)`.
- `effective_stability(base_stability, items) -> i32` —
  `base_stability + net_stability_modifier(items)`, floored at a balance-defined
  minimum so a loadout cannot drive stability negative.
- `affinity_bonus(items) -> Option<AffinityBonus>` — matches the equipped set
  against a `balance.rs` affinity table; `None` when no affinity matches.

ECS wrappers in `systems.rs` read components, call these, write results back —
no rule logic in the system.

### 3. Effective stability + pressure feed the existing math unchanged

`rules.rs` is **not** modified. The systems already construct
`CharacterStats::new(solar, lunar, stability)`. Itemization changes only the
inputs they pass:

- stability input → `effective_stability(base, items)`
- signature input → carry pressure by passing `solar + pressure` into the solar
  half (or an equivalent), so `instability = (signature + pressure) −
  effective_stability`.

Because `instability` and `is_corruption_risk` are both functions of
`signature − stability`, folding pressure into the signature side reproduces
"pressure adds to instability" with zero change to the corruption rules. This is
the smallest diff that realizes the MODIFIED `stability-and-corruption`
requirement and keeps a single source of truth for the corruption comparison.

Alternative considered — a dedicated `pressure` field threaded through
`CharacterStats`: rejected as a wider blast radius (every `CharacterStats`
constructor and the reward path) for no behavioral gain over the signature fold.

### 4. Weight capacity scales with stability

`weight_capacity = BASE_WEIGHT_CAPACITY + stability * CAPACITY_PER_STABILITY`
(from `balance.rs`). Higher stability (e.g. from physical gear) raises capacity,
so the weight/pressure trade-off is real: heavy physical gear is affordable
because it also lifts capacity, while pressurized magic gear stays light but
erodes the stability side.

### 5. Affinities as a balance-defined table

`Affinity` is a small enum/data table in `balance.rs` (e.g. Solar-Lunar
Alignment) mapping a match predicate over the equipped set to a bonus. The change
ships the hook, one example affinity (Balanced Alignment: one physical + one
magic item), and applies its potency bonus in combat: the matched set's per-mille
rides the existing item-bonus scale in `battle.rs`, added on top of the capped
item potency so a set bonus is never swallowed by the effect cap. Exact
affinities and magnitudes remain balance tuning. No new combat math — the bonus
reuses the existing potency modifier.

## Risks / Trade-offs

- **Stability floor.** If `effective_stability` can go negative, capacity and
  corruption both misbehave. Mitigated by flooring effective stability at a
  balance-defined minimum and testing the negative-modifier case.
- **Pressure double-count.** Folding pressure into the signature must not also
  inflate the essence/reward path. Mitigated by applying pressure only at the
  corruption/uniqueness stat construction, not in `apply_reward`.
- **`Item` gains a field.** Adding `archetype` touches every `Item` literal and
  `Item::new`. Mitigated by extending `Item::new` and updating the test helpers
  in one pass; the field is `Copy`, so the existing `Clone`-only constraint holds.
- **Byte-identical no-item path.** A character with no equipment must behave
  exactly as today. Mitigated by a regression test asserting the empty-loadout
  stats equal the base stability/signature.