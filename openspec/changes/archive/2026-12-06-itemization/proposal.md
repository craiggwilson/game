## Why

Items currently do almost nothing between fights: they carry combat effects
(the `item-combat` capability) and scale essence gains via `energy_modifier`, but
stability is a fixed character stat and there is no reason to choose one item
over another beyond its combat numbers. The brainstorming vision describes
itemization as the "Energy & Matter" system — physical gear anchors stability and
resists corruption, magic gear raises energy, and heavy or high-energy loads make
you harder to control. This change turns that vision into rules so the loadout
becomes a real lever on corruption and uniqueness risk, not just a damage list.

## What Changes

- Introduce **item archetypes** that shape an item's stat identity:
  - **Physical** — adds stability, adds weight, little or no energy pressure.
  - **Magic/Energy** — adds energy pressure, little stability, little weight.
  - **Artifact** — large swings in both stability and pressure; high impact,
    high risk.
- Introduce an **equip constraint based on weight capacity**: each item has a
  weight, the character has a weight capacity (scaled by stability), and the
  equipped set's total weight may not exceed that capacity. Physical gear is
  heavy; magic gear is light but pressurized.
- Introduce **energy pressure**: high-energy items contribute pressure that
  **adds to the character's instability** (the existing corruption input),
  reusing the corruption mechanic rather than inventing a parallel one.
- Make **effective stability derived**: the stability used by the corruption and
  uniqueness checks is the character's base stability plus the net stability
  modifier from equipped items (physical items raise it, artifacts can lower it).
- Add **set-bonus affinity hooks** as data (e.g. Solar/Lunar Alignment) so a
  matching equipped set can grant a bonus; the specific affinities and their
  numbers are balance, defined in the balance module.

## Capabilities

### New Capabilities

- `itemization`: Item archetypes, the weight-capacity equip constraint, energy
  pressure, and the archetype-driven stability/pressure modifiers an equipped
  item contributes.

### Modified Capabilities

- `stability-and-corruption`: The stability used in corruption and uniqueness
  checks becomes the character's effective (base + equipment) stability, and
  equipped energy pressure adds to the character's instability. The corruption
  threshold, control loss, degradation, and purification requirements are
  unchanged.

## Impact

- **New spec:** `itemization` (archetypes, weight capacity, pressure, stability
  modifiers).
- **Modified spec:** `stability-and-corruption` (effective stability and
  pressure-fed instability).
- **Code:** new itemization rules in `crates/game` (archetype, weight, pressure
  fields and pure resolution helpers), wired into the existing stability/signature
  and reward paths; all numbers as constants in `balance.rs`. No floats, no RNG.
- **Out of scope:** the concrete item roster, affinities beyond the one example
  shipped (Balanced Alignment), unique/legendary item tiers, and any inventory UI
  — this change defines the equip and stability/pressure mechanics only.