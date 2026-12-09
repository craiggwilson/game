# meta-progression Specification

## Purpose

Defines the between-run meta layer: Artifact Shards earned by reaching
depth, a save slot holding the shard balance and permanent unlocks, and the
two v1 unlock lanes — discovered era relics joining the offer pool and
starting perks granted through the existing innate machinery.

## Requirements

### Requirement: Deep runs earn Artifact Shards
The system SHALL award Artifact Shards as a pure function of the waves
reached in a run: the first shard at a balance-defined drop wave, then one
every balance-defined interval. Shards are credited to the save slot at run
end.

#### Scenario: A deep run earns shards
- **WHEN** a run reaches at least the first shard drop wave
- **THEN** the run has earned at least one shard, and one more for each
  further interval of waves reached

#### Scenario: A shallow run earns nothing
- **WHEN** a run ends before the first shard drop wave
- **THEN** the run has earned no shards

### Requirement: The save slot persists between runs
The system SHALL maintain a save slot holding the shard balance and the sets
of unlocked relics and perks. The save slot SHALL persist across runs, and
death SHALL reset the character while the save slot survives.

#### Scenario: Unlocks survive death
- **WHEN** a run ends in defeat
- **THEN** the character resets, but the shard balance and unlocks are
  unchanged

### Requirement: Shards spend on unlocks between runs
The system SHALL allow shards to be spent between runs on permanent unlocks and
on potions. A spend SHALL require an affordable balance. Each permanent unlock
SHALL be purchased at most once, while potions SHALL be purchasable repeatedly,
each purchase debiting the potion's shard cost and adding one potion to the
carry.

#### Scenario: A spend debits the balance
- **WHEN** a spend costing N shards is purchased with a balance of at least N
- **THEN** the balance decreases by N and the purchased unlock or potion is
  recorded

#### Scenario: An unaffordable spend is refused
- **WHEN** a spend is attempted with an insufficient balance
- **THEN** nothing is recorded and the balance is unchanged

#### Scenario: An unlock is purchased at most once
- **WHEN** an already-owned permanent unlock is offered for purchase
- **THEN** it cannot be purchased again

#### Scenario: A potion is purchased repeatedly
- **WHEN** a potion is purchased with an affordable balance
- **THEN** the balance decreases by the potion's cost and one potion is added
  to the carry, and the potion may be purchased again

### Requirement: Unlocked relics join the offer pool
The system SHALL keep discovered relics out of offers until unlocked, and
once unlocked SHALL include them in milestone-tier offers at the rare tier.
The base offer pool SHALL be unaffected by unlocks.

#### Scenario: A locked relic is never offered
- **WHEN** offers are generated while a relic is locked
- **THEN** no offer presents that relic

#### Scenario: An unlocked relic joins milestone offers
- **WHEN** offers are generated for a milestone wave and the relic is
  unlocked
- **THEN** the relic can appear among the offers, drawn at the rare tier

### Requirement: A chosen perk is granted at run start
The system SHALL allow an unlocked perk to be chosen before a run begins,
and the chosen perk SHALL be granted as an innate ability at run start,
folding into the existing potency and stability aggregation.

#### Scenario: A perk strengthens the next run from wave one
- **WHEN** a run begins with a chosen perk
- **THEN** the perk's grant affects the run through the same aggregation as
  a mid-run innate
