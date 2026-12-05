# stability-and-corruption Specification

## Purpose

Tracks stability as the force that keeps high energy controllable, the corruption state it prevents, and the purification that reverses corruption.

## Requirements

### Requirement: Stability resists corruption
The system SHALL track a stability value per character and SHALL compare it against the character's energy signature to determine corruption risk.

#### Scenario: Stability covers energy
- **WHEN** a character's stability is at or above its energy signature
- **THEN** the character is not at corruption risk regardless of energy level

#### Scenario: Energy outruns stability
- **WHEN** a character's energy signature exceeds its stability by more than the corruption margin
- **THEN** the character enters the corrupted state

### Requirement: Corrupted characters lose control
The system SHALL apply a loss-of-player-control penalty while a character is corrupted.

#### Scenario: Corruption takes control
- **WHEN** a character is in the corrupted state
- **THEN** the character acts on its own instead of following player input

#### Scenario: Corruption ends when stability recovers
- **WHEN** a corrupted character's stability rises back above its energy signature
- **THEN** the character returns to the normal state, and any item degradation is not reversed

### Requirement: Corruption grants power at the cost of items
The system SHALL increase a corrupted character's effective potency in proportion to its instability, and SHALL permanently degrade equipped items while the character remains corrupted.

#### Scenario: Corrupted character strikes harder
- **WHEN** a corrupted character participates in combat
- **THEN** its effective potency is increased by the corruption bonus defined in the balance module

#### Scenario: Deeper corruption means more power and more rot
- **WHEN** a corrupted character's instability (energy above stability) increases
- **THEN** its corruption potency bonus increases and equipped items degrade at least as fast

#### Scenario: Degradation outlives corruption
- **WHEN** a corrupted character is purified or recovers stability
- **THEN** the potency bonus ends but the item degradation remains

### Requirement: Purification removes corruption
The system SHALL allow purification through consumable items or specific ability synergies, reverting corruption without resetting the energy signature.

#### Scenario: Elixir purifies
- **WHEN** a corrupted character consumes a purification item
- **THEN** the corrupted state is removed and the energy signature is unchanged