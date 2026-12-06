# Spec Delta — shield-defense

## Purpose

Defines physical and magical shields as depletable defensive layers that absorb damage before Health, with overflow carrying into Health and a hook for rebuilding shields during battle.

## ADDED Requirements

### Requirement: Each combatant carries a physical and a magical shield
The system SHALL give every combatant (player and each enemy) two independent defensive values — a physical shield and a magical shield — which absorb incoming damage before Health.

#### Scenario: Shields absorb before Health
- **WHEN** a combatant with intact shields is attacked by a shield-targeting attack
- **THEN** the attack reduces the matching shield instead of Health

### Requirement: Shields deplete from hits and break at zero
The system SHALL reduce the matching shield by the attack's effective power, floored at zero, and SHALL allow attacks to proceed to Health once the matching shield is at zero.

#### Scenario: A hit chips the shield
- **WHEN** a physical attack of power P hits a combatant whose physical shield is at least P
- **THEN** the physical shield is reduced by P and Health is unchanged

#### Scenario: A broken shield stops absorbing
- **WHEN** a combatant's matching shield is at zero and a shield-targeting attack lands
- **THEN** the attack deals its effective power to Health

### Requirement: Overflow past a broken shield carries into Health
The system SHALL carry any portion of an attack's power that exceeds the remaining matching shield into Health.

#### Scenario: A heavy hit breaks through
- **WHEN** a physical attack of power 10 hits a combatant whose physical shield is 3
- **THEN** the physical shield is set to zero and 7 damage is dealt to Health

### Requirement: Shields can be rebuilt during battle
The system SHALL provide a mechanism (items or abilities) to restore a depleted shield during a battle; the specific rebuild mechanics are deferred to the items capability and are out of scope here.

#### Scenario: A rebuild restores shield
- **WHEN** a rebuild effect is applied to a combatant whose shield is partially or fully depleted
- **THEN** the shield is restored up to its maximum without exceeding it