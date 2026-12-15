# Spec Delta

## MODIFIED Requirements

### Requirement: Reward offers are generated deterministically from a seed
The system SHALL generate reward offers from the run seed, the wave index,
and the set of unlocked relics through a deterministic function, so the same
seed, wave, and unlocks always produce the same offers. Randomness SHALL be
confined to seeded streams — reward offers and combat chances (specced in
`combat-chances`); wave generation SHALL remain free of randomness.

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

## ADDED Requirements

### Requirement: Luck shifts offer generation toward better tiers
The system SHALL fold the player's total luck into offer generation, so the
same seed, wave, unlocks, and luck always produce the same offers, and
luck SHALL shift the draw weights toward the higher reward tiers wherever
those tiers are in the offered pool. Luck SHALL NOT touch essence.

#### Scenario: The same seed and luck yield the same offers
- **WHEN** offers are generated for a given seed, wave index, unlocked
  relic set, and luck total
- **THEN** generating again with the same seed, wave, unlocks, and luck
  produces identical offers

#### Scenario: Luck shifts milestone offers toward better tiers
- **WHEN** offers are generated for a milestone wave with a higher luck total
- **THEN** the higher tiers in the milestone pool carry greater draw weight
  than they would at zero luck

#### Scenario: Luck does not touch essence
- **WHEN** a victory's essence is granted
- **THEN** the amount is unaffected by the player's luck