# combat-resolution Specification

## Purpose

Resolves auto-battle encounters deterministically from potency, defense, and the participants' current energy state, with rewards that feed the energy loop.

## Requirements

### Requirement: Battles resolve from stats and energy state
The system SHALL resolve a combat encounter from attacker and defender potency and defense values, modified by each participant's current energy and stability state.

#### Scenario: Higher potency wins
- **WHEN** two characters with equal stability fight and one has higher effective potency
- **THEN** that character wins the encounter

#### Scenario: Unstable energy alters outcomes
- **WHEN** a character with energy above its stability participates in combat
- **THEN** its effective potency is modified by the instability factor defined in the design

### Requirement: Victories grant rewards
The system SHALL grant the winning side a reward from the encounter, including essence that feeds the energy signature and optionally an item.

#### Scenario: Winner gains essence
- **WHEN** a character wins an encounter
- **THEN** the character's energy signature increases by the encounter's essence reward

#### Scenario: Reward choice is presented
- **WHEN** an encounter is won in a run
- **THEN** the game presents a choice of rewards rather than always granting the same one

### Requirement: Resolution is deterministic and testable
The system SHALL resolve encounters through pure functions over plain data so outcomes can be unit-tested without a running app.

#### Scenario: Unit-testing a battle
- **WHEN** a test supplies two character states and an encounter definition
- **THEN** the resolution function returns the same winner and reward for the same inputs