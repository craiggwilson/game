# energy-signature Specification

## Purpose

Tracks a character's accumulated energy signature, the sources that grow it, and the Uniqueness threshold transition that defines the game's progression.

## Requirements

### Requirement: Energy signature accumulates
The system SHALL track an energy signature value per character that grows from combat victories and energy-bearing items, and SHALL NOT decrease on its own.

#### Scenario: Winning a battle grants energy
- **WHEN** a character wins a combat encounter
- **THEN** the character's energy signature increases by the encounter's essence reward

#### Scenario: Equipping an energy item raises the rate
- **WHEN** a character equips an item tagged as energy-bearing
- **THEN** the character's energy gains from subsequent sources are modified by that item's energy modifier

### Requirement: Energy has solar and lunar components
The system SHALL track solar and lunar energy as separate values per character, and the character's energy signature SHALL be their sum.

#### Scenario: A source grants one energy type
- **WHEN** a source grants energy of a specific type (solar or lunar)
- **THEN** that type's value increases and the signature reflects the new total

### Requirement: Uniqueness threshold triggers transformation
The system SHALL trigger a Uniqueness event when a character's energy signature crosses the uniqueness threshold, and the outcome SHALL depend on the character's stability at that moment.

#### Scenario: High stability yields uniqueness
- **WHEN** a character's energy signature crosses the uniqueness threshold while stability is at or above the required level
- **THEN** the character enters the Unique state and gains a unique ability

#### Scenario: Low stability yields transformation
- **WHEN** a character's energy signature crosses the uniqueness threshold while stability is below the required level
- **THEN** the character enters a temporary transformed state instead of becoming Unique

### Requirement: Uniqueness is permanent
The system SHALL NOT allow a character in the Unique state to leave it through any energy, stability, or corruption transition.

#### Scenario: Unique state never regresses
- **WHEN** a Unique character's energy or stability changes, or the character becomes corrupted
- **THEN** the character remains in the Unique state

### Requirement: Transformed state is temporary
The system SHALL end a transformed state after its duration expires, returning the character to its prior state with energy unchanged.

#### Scenario: Transformation expires
- **WHEN** a transformed character's duration elapses
- **THEN** the character reverts to its prior state and keeps its accumulated energy

### Requirement: Uniqueness is observable
The system SHALL expose the current energy signature and uniqueness state so presentation layers can render them without owning the logic.

#### Scenario: Reading character state
- **WHEN** a presentation layer queries a character's state
- **THEN** it receives the energy signature, threshold, and current uniqueness state as plain data