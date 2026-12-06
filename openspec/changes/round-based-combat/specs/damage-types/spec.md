# Spec Delta — damage-types

## Purpose

Defines the damage type list, how each type interacts with the two shields and Health, per-type resistance, immunity, and vulnerability, and poison as a damage-over-time status.

## ADDED Requirements

### Requirement: Damage comes in four types
The system SHALL support four damage types: physical, solar, lunar, and poison. Solar and lunar are the elemental types tied to the character's solar and lunar energy.

#### Scenario: An attack carries a type
- **WHEN** an attack is resolved
- **THEN** its damage is classified as exactly one of physical, solar, lunar, or poison

### Requirement: Physical targets the physical shield
The system SHALL have physical damage reduce the target's physical shield, with overflow into Health once the shield is broken.

#### Scenario: Physical hits the physical shield
- **WHEN** a physical attack lands on a combatant with an intact physical shield
- **THEN** the physical shield absorbs the damage and the magical shield is unaffected

### Requirement: Solar and lunar target the magical shield
The system SHALL have solar and lunar elemental damage reduce the target's magical shield, with overflow into Health once the shield is broken.

#### Scenario: Elemental hits the magical shield
- **WHEN** a solar attack lands on a combatant with an intact magical shield
- **THEN** the magical shield absorbs the damage and the physical shield is unaffected

### Requirement: Poison bypasses shields and damages over time
The system SHALL apply poison as a damage-over-time status that ignores both shields and deals damage directly to Health on subsequent rounds until it expires or is cleansed.

#### Scenario: Poison ticks Health directly
- **WHEN** a combatant with an active poison status begins a round
- **THEN** the poison deals its damage to Health regardless of the combatant's shields

#### Scenario: Poison can be cleansed
- **WHEN** a cleansing effect is applied to a poisoned combatant
- **THEN** the poison status is removed before it ticks again

### Requirement: Resistance, immunity, and vulnerability are per type
The system SHALL allow each combatant to carry a resistance value per damage type, and SHALL apply it to damage of that type — a positive value reduces the damage by a fixed amount, a negative value (vulnerability) amplifies it, and immunity reduces the damage to zero.

#### Scenario: An immunity nullifies a type
- **WHEN** an immune combatant is hit by damage of the type they are immune to
- **THEN** the combatant takes no damage from that attack

#### Scenario: Resistance reduces damage
- **WHEN** a resistant combatant is hit by damage of the resisted type
- **THEN** the combatant takes reduced damage of that type

#### Scenario: Vulnerability amplifies damage
- **WHEN** a combatant with a negative resistance (vulnerability) to a type is hit by damage of that type
- **THEN** the combatant takes amplified damage of that type

### Requirement: Preparation against immunities is possible
The system SHALL allow a loadout to include attacks of more than one type so that a combatant immune or resistant to one type can still be defeated with another.

#### Scenario: Countering an immunity
- **WHEN** an enemy is immune to physical damage
- **THEN** a player carrying solar, lunar, or poison damage can still deal damage to that enemy

### Requirement: Poison and ability sources differ by side
The system SHALL source the player's poison only from items or abilities, and SHALL allow enemies to innately apply poison or other typed damage as part of their stat table.

#### Scenario: An enemy poisons innately
- **WHEN** an enemy with an innate poison ability attacks the player
- **THEN** the player is poisoned without the player carrying any poison item

#### Scenario: The player's poison is item-driven
- **WHEN** the player applies poison
- **THEN** it comes from an equipped item or ability, not from an innate trait