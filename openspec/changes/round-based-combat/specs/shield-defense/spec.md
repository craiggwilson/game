# Spec Delta — shield-defense

## Purpose

Defines the physical shield as a depletable defensive layer that absorbs physical damage before Health, with overflow carrying into Health and a hook for rebuilding the shield during battle. Solar, lunar, and poison damage bypass the shield and land on Health directly (see damage-types).

## ADDED Requirements

### Requirement: Each combatant carries a physical shield
The system SHALL give every combatant (player and each enemy) a physical shield that absorbs incoming physical damage before Health. This is the only shield: solar, lunar, and poison damage bypass it and land on Health directly.

#### Scenario: The shield absorbs physical damage before Health
- **WHEN** a combatant with an intact physical shield is hit by a physical attack
- **THEN** the attack reduces the physical shield instead of Health

### Requirement: The shield depletes from hits and breaks at zero
The system SHALL reduce the physical shield by the attack's effective power, floored at zero, and SHALL allow physical attacks to proceed to Health once the shield is at zero.

#### Scenario: A hit chips the shield
- **WHEN** a physical attack of power P hits a combatant whose physical shield is at least P
- **THEN** the physical shield is reduced by P and Health is unchanged

#### Scenario: A broken shield stops absorbing
- **WHEN** a combatant's physical shield is at zero and a physical attack lands
- **THEN** the attack deals its effective power to Health

### Requirement: Overflow past a broken shield carries into Health
The system SHALL carry any portion of a physical attack's power that exceeds the remaining physical shield into Health.

#### Scenario: A heavy hit breaks through
- **WHEN** a physical attack of power 10 hits a combatant whose physical shield is 3
- **THEN** the physical shield is set to zero and 7 damage is dealt to Health

### Requirement: The shield can be rebuilt during battle
The system SHALL provide a mechanism (items or abilities) to restore a depleted physical shield during a battle; the specific rebuild mechanics are deferred to the items capability and are out of scope here.

#### Scenario: A rebuild restores the shield
- **WHEN** a rebuild effect is applied to a combatant whose physical shield is partially or fully depleted
- **THEN** the shield is restored up to its maximum without exceeding it