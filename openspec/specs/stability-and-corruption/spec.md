# stability-and-corruption Specification

## Purpose

Tracks stability as the force that keeps high energy controllable, the corruption state it prevents, and the purification that reverses corruption.

## Requirements

### Requirement: Stability resists corruption
The system SHALL track an effective stability per character, computed as the character's base stability plus the net stability modifier of its equipped loadout, and SHALL compare that effective stability against the character's energy signature to determine corruption risk. The comparison SHALL treat the equipped loadout's energy pressure as an addition to the character's instability, so pressure counts against stability the same way excess energy does.

#### Scenario: Stability covers energy
- **WHEN** a character's effective stability is at or above its energy signature and its equipped loadout adds no energy pressure
- **THEN** the character is not at corruption risk regardless of energy level

#### Scenario: Energy outruns stability
- **WHEN** a character's energy signature exceeds its effective stability by more than the corruption margin, after the loadout's energy pressure is added to the character's instability
- **THEN** the character enters the corrupted state

#### Scenario: Equipment shifts the stability floor
- **WHEN** a character equips items whose net stability modifier changes its effective stability
- **THEN** the corruption comparison uses the new effective stability, so stability-raising gear reduces corruption risk and stability-lowering gear increases it

#### Scenario: Pressure adds to instability
- **WHEN** a character equips items contributing energy pressure
- **THEN** that pressure raises the character's instability for the corruption comparison, even when the character's base stability is unchanged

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
The system SHALL allow purification through equipped purification items,
reverting the corrupted state without resetting the energy signature.
Purification SHALL occur during state progression, after item degradation and
before the uniqueness transition is re-evaluated, so a purified character whose
signature meets the uniqueness threshold can become unique in the same state
progression step.

#### Scenario: Elixir purifies
- **WHEN** a corrupted character with an equipped purification item progresses
  state
- **THEN** the corrupted state is removed and the energy signature is unchanged

#### Scenario: Purification opens the uniqueness gate
- **WHEN** a corrupted character carrying a purification item is purified while
  its signature meets the uniqueness threshold and containment holds
- **THEN** the character becomes unique in the same state progression step

#### Scenario: No purification item, corruption persists
- **WHEN** a corrupted character carries no equipped purification item
- **THEN** the corrupted state persists unless its stability recovers