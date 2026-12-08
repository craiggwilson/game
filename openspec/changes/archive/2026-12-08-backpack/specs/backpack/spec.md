# Spec Delta — backpack

## Purpose

Defines the character's backpack: a count-capped carry space for slotless
items, the aura carried items grant, and the routing of reward picks through
equipment and pack before anything is left behind.

## ADDED Requirements

### Requirement: The character carries a backpack with a count capacity
The system SHALL give the character a backpack that carries a balance-defined
number of items, and SHALL count each carried item as one against that
capacity. Weight capacity SHALL NOT apply to the backpack; weight remains the
equipment constraint.

#### Scenario: The pack accepts items up to its capacity
- **WHEN** the backpack holds fewer items than its capacity
- **THEN** another item may be carried in the pack

#### Scenario: A full pack rejects further items
- **WHEN** the backpack holds its capacity in items
- **THEN** a further item cannot be carried

### Requirement: Items can be carried without a slot
The system SHALL allow an item to be carried in the backpack instead of
equipped in a slot. A carried item SHALL grant its explicit effects as an
aura, folded into the same aggregation points as equipped items' effects, and
SHALL NOT contribute the equipped loadout's identity: archetype stability
profiles, energy pressure, weight, or affinity membership.

#### Scenario: A carried item's aura applies
- **WHEN** an item carrying explicit effects is in the backpack
- **THEN** those effects contribute to the character alongside the equipped
  items' effects

#### Scenario: A carried item is not part of the loadout
- **WHEN** an item is carried in the backpack
- **THEN** it contributes no archetype stability profile, no pressure, no
  weight, and does not count toward affinity matching

### Requirement: Reward picks route through the pack before being left behind
The system SHALL apply a chosen item to the equipped loadout when the equip
check passes, to the backpack when the equip check fails but the pack has
room, and SHALL leave the item behind only when neither accepts it. A
slotless item SHALL route to the pack.

#### Scenario: A pick that fails equipment is packed
- **WHEN** the chosen item fails the equip check and the pack has room
- **THEN** the item is carried in the pack

#### Scenario: A pick with nowhere to go is left behind
- **WHEN** the chosen item fails the equip check and the pack is full
- **THEN** the item is left behind