# Spec Delta — itemization

## Purpose

Adds body-part equipment slots to equip eligibility: every item occupies one
slot, each slot type has a balance-defined capacity (rings hold two), and the
rejection reports which constraint failed alongside the unchanged
weight-capacity rule.

## ADDED Requirements

### Requirement: Items occupy equipment slots
The system SHALL assign every item to exactly one equipment slot from a
defined slot set (helmet, body, boots, hand, ring, necklace), and SHALL cap
how many items each slot type may hold — hand and ring slots hold two items
each, every other slot holds one — with the caps defined in the balance
module. Hand items SHALL be interchangeable: an item's slot is its type, not
a left or right position. An item's slot assignment is content data defined
with the item, not hard-coded at the use site.

#### Scenario: An item occupies its slot
- **WHEN** an item is equipped
- **THEN** it counts toward its slot type's capacity

#### Scenario: Hand and ring slots hold two items
- **WHEN** two hand items are equipped
- **THEN** both remain equipped and a third hand item is rejected

#### Scenario: Hand items are interchangeable
- **WHEN** any two hand items are equipped
- **THEN** they occupy the hand slots regardless of any left or right
  distinction

#### Scenario: Slot capacities come from balance
- **WHEN** a slot's capacity is consulted
- **THEN** it comes from the balance module's defined cap, not a use-site
  constant

### Requirement: Two-handed items occupy both hand slots
The system SHALL allow an item to be marked two-handed. A two-handed hand
item SHALL occupy both hand slots: it is equippable only while both hand
positions are free, and while it is equipped no other hand item may be
equipped. Hand occupancy SHALL be counted in slot positions, with a
two-handed item counting as two.

#### Scenario: A two-handed item blocks the other hand
- **WHEN** a two-handed item is equipped
- **THEN** the other hand position is occupied and a one-handed hand item
  is rejected

#### Scenario: Two-handed and dual-wield are alternatives
- **WHEN** both hand positions are free
- **THEN** either one two-handed item or two one-handed hand items may be
  equipped, but not a mix of the two

#### Scenario: A two-handed item is rejected against a filled hand
- **WHEN** a hand position is already occupied and a two-handed item would
  be equipped
- **THEN** the two-handed item cannot be equipped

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