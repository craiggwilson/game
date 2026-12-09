# Spec Delta — meta-progression

## Purpose

Extends the between-runs spend: Artifact Shards buy not only permanent unlocks
(at most once each) but also consumable potions, which may be purchased
repeatedly at their shard cost.

## MODIFIED Requirements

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
