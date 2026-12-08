# Spec Delta — reward-choice

## Purpose

Routes chosen items through the backpack: a pick that fails the equip check
is packed when the pack has room, and is left behind only when neither
equipment nor pack accepts it (see `backpack`).

## MODIFIED Requirements

### Requirement: Victories present a choice of rewards
The system SHALL present exactly three distinct reward options after each
victory in a run, and SHALL apply the chosen option. An option may be an item
or an innate ability. An item is applied through the equip check first, then
the backpack, and is left behind only when neither accepts it (see
`backpack`).

#### Scenario: Three options are offered
- **WHEN** a victory is won in a run
- **THEN** exactly three distinct reward options are presented and the chosen
  one is applied

#### Scenario: A chosen item is equipped or left behind by capacity
- **WHEN** the chosen reward is an item
- **THEN** it is applied through the equip check (weight capacity and slot
  limits), or packed when the equip check fails and the backpack has room,
  and left behind only when neither accepts it