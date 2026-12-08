# Spec Delta — backpack

## Purpose

Adds the return path to the inventory: equipped items can be moved to the
backpack, and carried items can be moved to the equipped loadout. Movement
respects the existing equip check and pack capacity, and every loadout
consequence recomputes from the new arrangement.

## ADDED Requirements

### Requirement: Equipped items can be moved to the backpack
The system SHALL allow an equipped item to be moved into the backpack when
the backpack has room, and SHALL reject the move when the backpack is at its
capacity. Moving preserves the item's condition and effects.

#### Scenario: An equipped item is packed
- **WHEN** an equipped item is moved to the backpack and the backpack has room
- **THEN** the item is carried in the backpack and is no longer equipped

#### Scenario: A full backpack rejects unequipping
- **WHEN** an equipped item is moved while the backpack holds its capacity
- **THEN** the move is rejected and the item stays equipped

### Requirement: Carried items can be moved to the loadout
The system SHALL allow an item carried in the backpack to join the equipped
loadout when it passes the equip check (slot positions and weight), and
SHALL reject the move otherwise. Moving preserves the item's condition and
effects.

#### Scenario: A carried item is equipped
- **WHEN** a carried item is moved to the loadout and passes the equip check
- **THEN** the item is equipped and is no longer carried

#### Scenario: A failed equip check rejects equipping
- **WHEN** a carried item is moved while its slot is full or the loadout is
  overweight
- **THEN** the move is rejected and the item stays carried

### Requirement: Loadout consequences follow the current arrangement
The system SHALL derive every loadout consequence — set completion, affinity,
net stability, and corruption margins — from the currently equipped items, so
any move recomputes them automatically. Unequipping a completed set's last
member below its threshold stops the set's bonus.

#### Scenario: A moved item recomputes the loadout
- **WHEN** an item is moved between the loadout and the backpack
- **THEN** set completion, affinity, stability, and corruption margins
  reflect the new arrangement

#### Scenario: Breaking a set stops its bonus
- **WHEN** unequipping drops a completed set below its threshold
- **THEN** that set's bonus no longer applies