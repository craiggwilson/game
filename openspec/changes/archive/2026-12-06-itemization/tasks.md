# Tasks

## 1. Balance constants (balance.rs)

- [x] 1.1 Add `ItemArchetype` profiles: per-archetype stability modifier, weight,
  and pressure constants (`PHYSICAL_*`, `MAGIC_*`, `ARTIFACT_*`).
- [x] 1.2 Add weight-capacity constants (`BASE_WEIGHT_CAPACITY`,
  `CAPACITY_PER_STABILITY`) and the effective-stability floor
  (`MIN_EFFECTIVE_STABILITY`).
- [x] 1.3 Add the affinity table: one or two example affinities (e.g.
  Solar-Lunar Alignment) mapping a match over the equipped set to a bonus, with
  their magnitudes as constants.
- [x] 1.4 Add pure lookups `archetype_stability`, `archetype_weight`,
  `archetype_pressure` and `weight_capacity(base_stability)`.

## 2. Item component (components.rs)

- [x] 2.1 Add `archetype: ItemArchetype` to `Item`; extend `Item::new` to take
  (or default) the archetype and update every `Item` literal in the crate and
  tests so the field is set.
- [x] 2.2 Confirm `Item` stays `Copy`-safe (the new field is `Copy`); keep the
  existing `Clone` derive and doc comment accurate.

## 3. Itemization rules (new itemization.rs)

- [x] 3.1 Implement `net_stability_modifier(items)`, `total_weight(items)`,
  `total_pressure(items)` as pure folds over archetype profiles.
- [x] 3.2 Implement `effective_stability(base, items)` (base + net modifier,
  floored at `MIN_EFFECTIVE_STABILITY`).
- [x] 3.3 Implement `can_equip(items, candidate, base_stability)` against
  `weight_capacity`.
- [x] 3.4 Implement `affinity_bonus(items)` over the balance affinity table,
  returning `Option<AffinityBonus>`.
- [x] 3.5 Unit tests: physical raises net stability, magic adds pressure with no
  weight, artifact swings both ways; capacity rises with stability; an
  overweight candidate is rejected; a negative net modifier floors correctly; an
  unmatched set yields no affinity bonus.
- [x] 3.6 Fold the matched set's affinity potency onto the combat item-bonus
  path (`battle.rs`), reusing the existing per-mille scale, and add a battle
  test proving a matched set out-damages an unmatched one.

## 4. Wire effective stability + pressure (systems.rs)

- [x] 4.1 In `uniqueness_system` and `corruption_system`, build `CharacterStats`
  from `effective_stability(base, items)` and carry pressure into the signature
  side, leaving `rules.rs` untouched.
- [x] 4.2 Ensure pressure is applied only at corruption/uniqueness stat
  construction, never in `apply_reward` (no essence double-count).
- [x] 4.3 Add a regression test: an unequipped character's stats equal the base
  stability/signature (no-item path byte-identical).
- [x] 4.4 Add a system test: pressurized/stability-shifting gear moves the
  corruption outcome as the MODIFIED `stability-and-corruption` scenarios state.

## 5. Verification

- [x] 5.1 `cargo test` green (new itemization tests + existing 81 still pass).
- [x] 5.2 `cargo clippy --all --all-targets -- -D warnings` exit 0.
- [x] 5.3 `cargo fmt --check` exit 0.
- [x] 5.4 `openspec validate "itemization"` valid.
- [x] 5.5 Commit locally with jj (no push).