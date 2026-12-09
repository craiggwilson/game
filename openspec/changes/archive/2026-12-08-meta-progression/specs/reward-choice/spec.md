# Spec Delta — reward-choice

## Purpose

Modifies the determinism requirement: reward offers are a pure function of
the run seed, the wave index, and the unlocked relic set, so the
determinism guarantee survives meta-progression unlocks entering the pool.

## MODIFIED Requirements

### Requirement: Reward offers are generated deterministically from a seed
The system SHALL generate reward offers from the run seed, the wave index,
and the set of unlocked relics through a deterministic function, so the same
seed, wave, and unlocks always produce the same offers. Randomness SHALL be
confined to reward offers; wave generation SHALL remain free of randomness.

#### Scenario: The same seed and wave yield the same offers
- **WHEN** offers are generated for a given seed, wave index, and unlocked
  relic set
- **THEN** generating again with the same seed, wave, and unlocks produces
  identical offers

#### Scenario: Offers vary across waves and seeds
- **WHEN** offers are generated for different wave indices or different
  seeds
- **THEN** the offers differ according to the generation function

#### Scenario: Unlocks change the pool
- **WHEN** offers are generated with a different unlocked relic set
- **THEN** unlocked relics can appear in the offers while locked relics
  never do