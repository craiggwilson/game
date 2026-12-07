# Spec Delta — stability-and-corruption

## Purpose

Defines how corruption is reversed: equipped purification items remove the
corrupted state during state progression without touching the energy signature,
and purification reopens the gate to Uniqueness in the same step.

## MODIFIED Requirements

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