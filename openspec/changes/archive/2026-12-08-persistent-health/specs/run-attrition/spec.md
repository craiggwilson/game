# Spec Delta — run-attrition

## Purpose

Defines the within-run attrition model: the player's Health persists from one
wave's fight to the next, shields remain a per-battle buffer, and the sanctum
fully heals a new run — so a run is a cumulative war of attrition whose
recovery is an explicit resource rather than a silent reset.

## ADDED Requirements

### Requirement: Health persists between waves
The system SHALL carry the player's Health from the end of one wave's fight
into the next wave's fight, so damage taken across a run accumulates and is
not erased between waves. Potency and the rest of the battle-start state SHALL
remain per-battle; Health alone persists.

#### Scenario: Damage carries into the next wave
- **WHEN** a wave's fight ends with the player above zero Health
- **THEN** the next wave begins at that carried-over Health rather than at the
  battle-start maximum

#### Scenario: Attrition accumulates across a run
- **WHEN** a run clears several waves without recovery
- **THEN** the player's starting Health for each successive wave reflects the
  damage taken in earlier waves

### Requirement: Shields reset at the start of each battle
The system SHALL rebuild the player's shields at the start of each battle, so
shields remain a per-battle buffer independent of the carried-over Health.

#### Scenario: Shields are full at each battle start
- **WHEN** a new battle begins
- **THEN** the player's shields start at their maximum regardless of the
  Health carried into the battle

### Requirement: A new run begins at full Health
The system SHALL restore the player to full Health when a new run begins in the
sanctum, preserving the roguelite loop in which death resets the character.
Within a run the system SHALL NOT regenerate Health between waves silently;
recovery within a run is an explicit resource.

#### Scenario: The sanctum resets Health
- **WHEN** a new run begins after a defeat
- **THEN** the player starts the first wave at full Health

#### Scenario: No silent between-wave regen
- **WHEN** a wave is cleared without any recovery being applied
- **THEN** the Health carried into the next wave equals the Health the player
  ended the previous wave with
