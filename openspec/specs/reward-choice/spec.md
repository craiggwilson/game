# reward-choice Specification

## Purpose

Defines post-victory reward choice: three distinct offers generated
deterministically from a run seed, milestone waves presenting better tiers,
innate abilities offered at some milestones, and the chosen reward applying
through the existing weight-capacity rules.

## Requirements

### Requirement: Victories present a choice of rewards
The system SHALL present exactly three distinct reward options after each
victory in a run, and SHALL apply the chosen option. An option may be an item
or an innate ability. An item is applied through the equip check first, then
the backpack, and is left behind only when neither accepts it (see
`backpack`).

#### Scenario: Three options are offered
- **WHEN** a victory is won in a run
- **THEN** exactly three distinct reward options are presented and the chosen
  one is applied

#### Scenario: A chosen item is equipped or left behind by capacity
- **WHEN** the chosen reward is an item
- **THEN** it is applied through the equip check (weight capacity and slot
  limits), or packed when the equip check fails and the backpack has room,
  and left behind only when neither accepts it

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

### Requirement: Milestone waves present better reward tiers
The system SHALL designate milestone waves using a balance-module constant and
SHALL present offers drawn from a higher reward tier at milestones than at
ordinary waves.

#### Scenario: Milestone offers include higher tiers
- **WHEN** offers are generated for a milestone wave
- **THEN** the offers draw from a pool that includes higher-tier options than
  an ordinary wave's offers

### Requirement: Some milestones offer innate abilities
The system SHALL present innate abilities as reward options at some milestone
waves. An innate ability SHALL be a permanent grant that is not an item: it
SHALL occupy no weight, SHALL have no condition, SHALL never degrade, and
SHALL fold into the character's existing potency and stability aggregation
points.

#### Scenario: A milestone presents an innate ability
- **WHEN** offers are generated for a milestone that presents innate abilities
- **THEN** one of the options is an innate ability

#### Scenario: A granted innate ability is permanent
- **WHEN** an innate ability is chosen and granted
- **THEN** it applies for the rest of the run, occupies no weight, and is
  unaffected by item degradation or corruption

### Requirement: Innate abilities fold into existing stats
The system SHALL fold granted innate abilities into the same potency and
stability aggregation points that equipped items use, so an innate ability
affects combat and corruption through the existing rules rather than a new
math path.

#### Scenario: An innate potency grant strikes harder
- **WHEN** a character carries an innate ability granting potency
- **THEN** its combat potency reflects the grant alongside any item effects

#### Scenario: An innate stability grant shifts the corruption line
- **WHEN** a character carries an innate ability granting stability
- **THEN** the corruption comparison uses effective stability including the
  grant
