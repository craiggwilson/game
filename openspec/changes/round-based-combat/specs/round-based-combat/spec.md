# Spec Delta

## Purpose

Defines the sustained, round-based battle loop in which one player faces a formation of N enemies, resolving each exchange from the existing potency/defense/energy mechanics.

## ADDED Requirements

### Requirement: Battles proceed in rounds against a formation
The system SHALL resolve a battle as a sequence of rounds between a single player and a formation of N enemies, and SHALL end when all enemies are defeated (victory) or the player's Health reaches 0 (defeat).

#### Scenario: Victory clears the formation
- **WHEN** every enemy in the formation has been defeated
- **THEN** the battle ends in victory and grants the encounter's rewards

#### Scenario: Defeat at zero Health
- **WHEN** the player's Health reaches 0
- **THEN** the battle ends in defeat

### Requirement: The player strikes the frontmost enemy each round
The system SHALL have the player attack the frontmost surviving enemy once per round, dealing damage equal to the amount by which the player's effective potency exceeds that enemy's effective defense.

#### Scenario: Breakthrough deals damage
- **WHEN** the player's effective potency exceeds the frontmost enemy's effective defense
- **THEN** that enemy loses Health equal to the breakthrough margin

#### Scenario: A defeated enemy leaves the formation
- **WHEN** an enemy's Health reaches 0 from an attack
- **THEN** the enemy is removed and the next survivor becomes the frontmost target

### Requirement: Every surviving enemy strikes back each round
The system SHALL have every surviving enemy attack the player once per round, each dealing damage equal to the amount by which its effective potency exceeds the player's effective defense.

#### Scenario: The swarm applies pressure
- **WHEN** multiple enemies survive the player's strike
- **THEN** each of them deals damage to the player in the same round

### Requirement: Attacks always make progress
The system SHALL guarantee that a landed attack deals at least a chip amount of damage so battles progress toward a conclusion.

#### Scenario: A blocked hit still chips
- **WHEN** an attack's effective potency does not exceed the target's effective defense
- **THEN** the target still loses at least the chip amount of Health

### Requirement: Energy and lifecycle states tick each round
The system SHALL advance the energy/stability/corruption state machine once per round so transformation durations expire and corruption is evaluated during the battle.

#### Scenario: Corruption applies each round
- **WHEN** the player is in the corrupted state at the start of a round
- **THEN** the player's attacks that round benefit from the corruption potency bonus and equipped items degrade

### Requirement: Battle resolution is deterministic and testable
The system SHALL resolve battles through pure functions over plain data so outcomes can be unit-tested without a running app.

#### Scenario: Unit-testing a battle
- **WHEN** a test supplies a player state, a formation, and balance constants
- **THEN** the resolution produces the same round-by-round outcome and result for the same inputs