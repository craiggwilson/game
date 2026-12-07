# Spec Delta — wave-progression

## Purpose

Defines how successive wave encounters are generated: deterministic generation
from the wave index, difficulty that scales with the index, and the guarantee
that scaling outpaces bounded player growth so a run ends in defeat.

## ADDED Requirements

### Requirement: Waves are generated deterministically from their index
The system SHALL generate each wave's encounter formation from the wave index
alone, without randomness, so the same index always produces the same
formation, enemy stats, and enemy identities.

#### Scenario: The same wave index yields the same encounter
- **WHEN** a wave is generated for a given index
- **THEN** generating again for that index produces an identical formation and
  enemy stats

#### Scenario: Generation needs only the index
- **WHEN** a wave is generated
- **THEN** the generation inputs are the wave index and balance constants, with
  no random seed or prior run state

### Requirement: Generated enemies carry deterministic identities
The system SHALL assign each generated enemy a display name drawn
deterministically from a fixed name pool, so encounters are legible and
reproducible across frontends.

#### Scenario: Identities are reproducible
- **WHEN** a wave is generated twice for the same index
- **THEN** its enemies carry the same names in the same order

### Requirement: Wave difficulty scales with the wave index
The system SHALL scale wave difficulty — enemy count and enemy stats — with the
wave index using constants defined in the balance module, and SHALL NOT make a
later wave weaker in aggregate strength than an earlier one.

#### Scenario: Later waves are not easier
- **WHEN** wave N+1 is generated
- **THEN** its aggregate enemy strength is greater than or equal to wave N's

#### Scenario: Scaling lives in balance constants
- **WHEN** wave stats are computed
- **THEN** the scaling values come from the balance module rather than being
  hard-coded in the generation logic

### Requirement: Scaling outpaces bounded growth so runs end
The system SHALL scale wave difficulty without bound with the wave index, so
that sufficiently high waves exceed any loadout achievable within the game's
weight-capacity rules, guaranteeing that a run eventually ends in defeat.

#### Scenario: High waves outmatch the strongest loadout
- **WHEN** a wave is generated whose enemy power exceeds what any equippable
  loadout can sustain
- **THEN** those enemies' stats keep growing with the wave index without being
  capped at a level a finite loadout could match indefinitely