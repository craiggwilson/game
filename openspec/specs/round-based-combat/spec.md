# round-based-combat Specification

## Purpose

Defines the sustained round-based battle structure in which one player faces a formation of N enemies, resolving the fight in rounds until one side is eliminated, with per-enemy essence rewards.

## Requirements

### Requirement: Battles proceed in rounds against a formation
The system SHALL resolve a battle as a sequence of rounds between a single player and a formation of N enemies, and SHALL end when all enemies are defeated (victory), the player's Health reaches 0 (defeat), or the player retreats (retreating is specced in the `retreat` capability).

#### Scenario: Victory clears the formation
- **WHEN** every enemy in the formation has been defeated
- **THEN** the battle ends in victory

#### Scenario: Defeat at zero Health
- **WHEN** the player's Health reaches 0
- **THEN** the battle ends in defeat

#### Scenario: Retreat ends the battle early
- **WHEN** the player retreats while the battle is between rounds
- **THEN** the battle ends as retreated, with neither side eliminated

### Requirement: Each defeated enemy immediately grants essence
The system SHALL grant the defeated enemy's essence to the player's signature at the moment the enemy is defeated, so the player's energy signature can grow and shift mid-battle.

#### Scenario: Essence feeds the signature mid-battle
- **WHEN** an enemy is defeated
- **THEN** that enemy's essence is added to the player's signature immediately

#### Scenario: Mid-battle essence can trigger corruption
- **WHEN** a mid-battle essence gain pushes the player's signature across the corruption margin
- **THEN** the player enters the corrupted state on the next state tick

### Requirement: The player's loadout strikes each round
The system SHALL have the player fire its entire attack loadout each round, each attack targeting the frontmost surviving enemy at the moment it resolves — unless a designated target stands, in which case the volley targets the designated enemy — so that a kill carries the rest of the volley onto the next frontmost survivor.

#### Scenario: The frontmost enemy is targeted
- **WHEN** a round begins with at least one enemy surviving and no designated target stands
- **THEN** every attack in the player's loadout fires, each against the frontmost surviving enemy at that moment

#### Scenario: A kill carries the volley onto the next enemy
- **WHEN** an attack in the player's volley defeats its current target
- **THEN** the next attack in the same volley targets the next frontmost survivor

#### Scenario: A designated target redirects the volley
- **WHEN** a round resolves while a designated enemy stands
- **THEN** every attack in the player's loadout targets the designated enemy

#### Scenario: A fallen designation falls back to the frontmost
- **WHEN** the designated enemy does not stand at the moment the volley resolves
- **THEN** the volley targets the frontmost surviving enemy

### Requirement: Every surviving enemy strikes back each round
The system SHALL have every surviving enemy fire its entire attack loadout at the player each round.

#### Scenario: The swarm applies pressure
- **WHEN** multiple enemies survive the player's strike
- **THEN** each of them fires its loadout at the player in the same round

### Requirement: Energy and lifecycle states tick each round
The system SHALL advance the energy/stability/corruption state machine once per round so transformation durations expire and corruption is evaluated during the battle.

#### Scenario: Corruption is evaluated during battle
- **WHEN** a round resolves
- **THEN** the player's transformation ticks advance and the corruption state is re-evaluated against the player's current energy and stability

### Requirement: Battle resolution is deterministic and testable
The system SHALL resolve battles through pure functions over plain data so outcomes can be unit-tested without a running app.

#### Scenario: Unit-testing a battle
- **WHEN** a test supplies a player state, a formation, and balance constants
- **THEN** the resolution produces the same round-by-round outcome and result for the same inputs