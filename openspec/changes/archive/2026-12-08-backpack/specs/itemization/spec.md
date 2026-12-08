# Spec Delta — itemization

## Purpose

Relaxes the slot requirement for carried items: equipped items still occupy
exactly one slot, but items carried in the backpack (see `backpack`) carry no
slot and occupy no equipment position.

## MODIFIED Requirements

### Requirement: Items occupy equipment slots
The system SHALL assign every equipped item to exactly one equipment slot
from a defined slot set (helmet, body, boots, hand, ring, necklace), and
SHALL cap how many items each slot type may hold, with the caps defined in
the balance module. Hand items SHALL be interchangeable. An item's slot
assignment is content data defined with the item, not hard-coded at the use
site. Items carried in the backpack (see `backpack`) carry no slot.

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

#### Scenario: A carried item occupies no slot
- **WHEN** an item is carried in the backpack
- **THEN** it occupies no equipment slot and counts toward no slot capacity