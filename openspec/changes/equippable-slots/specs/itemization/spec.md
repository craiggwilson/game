# Spec Delta — itemization

## Purpose

Adds body-part equipment slots to equip eligibility: every item occupies one
slot, each slot type has a balance-defined capacity (rings hold two), and the
rejection reports which constraint failed alongside the unchanged
weight-capacity rule.

## ADDED Requirements

### Requirement: Items occupy equipment slots
The system SHALL assign every item to exactly one equipment slot from a
defined slot set (helmet, body, boots, right hand, left hand, ring, necklace),
and SHALL cap how many items each slot type may hold, with the caps defined in
the balance module. An item's slot assignment is content data defined with the
item, not hard-coded at the use site.

#### Scenario: An item occupies its slot
- **WHEN** an item is equipped
- **THEN** it counts toward its slot type's capacity

#### Scenario: Rings hold two items
- **WHEN** two ring items are equipped
- **THEN** both remain equipped and a third ring item is rejected

#### Scenario: Slot capacities come from balance
- **WHEN** a slot's capacity is consulted
- **THEN** it comes from the balance module's defined cap, not a use-site
  constant

## MODIFIED Requirements

### Requirement: Equipping is limited by weight capacity
The system SHALL give the character a weight capacity and SHALL cap the number
of items each equipment slot type may hold, and SHALL allow an item to be
equipped only while both constraints hold: the candidate's slot still has a
free position, and the total weight of the equipped set stays within the
weight capacity. Both limits SHALL be defined in the balance module.

#### Scenario: A loadout within capacity may be equipped
- **WHEN** the candidate's slot has a free position and the total weight of a
  candidate equipped set is at or below the character's weight capacity
- **THEN** the set is equippable

#### Scenario: An overweight loadout is rejected
- **WHEN** equipping an item would push the set's total weight above the
  character's weight capacity
- **THEN** the item cannot be equipped

#### Scenario: Higher stability raises capacity
- **WHEN** a character's stability increases
- **THEN** its weight capacity rises, allowing a heavier loadout

#### Scenario: A full slot rejects the item
- **WHEN** the candidate's slot type already holds its maximum number of
  items, even while the loadout is within weight capacity
- **THEN** the item cannot be equipped

#### Scenario: Slot limits are independent per slot type
- **WHEN** one slot type's capacity is reached
- **THEN** items of other slot types remain equippable subject to their own
  capacities