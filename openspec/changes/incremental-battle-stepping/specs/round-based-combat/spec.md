# Spec Delta — round-based-combat

## ADDED Requirements

### Requirement: Combat is incrementally steppable per exchange
The system SHALL be able to drive a battle incrementally, advancing one exchange
at a time — each step a single poison tick, item effect, queued potion, volley
attack, auto-drink, or enemy counterattack — applied to the live battle model as
it resolves. Resolving the battle whole SHALL drive the same steps to
completion, and the per-round trace and result SHALL be identical whether the
battle is stepped per exchange, stepped per round, or resolved whole.

#### Scenario: Each exchange is its own step
- **WHEN** a battle is driven step by step
- **THEN** each poison tick, each volley attack, and each enemy counterattack is
  an individual step, applied to the live battle model as it lands

#### Scenario: Instant resolve drives the same steps
- **WHEN** a battle is resolved whole from the same starting state
- **THEN** the resolver drives the same sequence of steps to completion,
  producing the same per-round trace and the same result as stepping

#### Scenario: Granularity does not change outcomes
- **WHEN** the same battle is driven per exchange, per round, and resolved whole
- **THEN** all three produce an identical per-round trace and an identical result

#### Scenario: Between-round agency is unchanged
- **WHEN** a battle is stepped per exchange
- **THEN** rounds remain the unit of between-round agency: designation, potion
  use, and active trigger firing still occur between rounds, unchanged

### Requirement: The battle log is self-contained for reconstruction
Every exchange recorded on the per-round log SHALL name the combatant it acted
on, so a consumer can replay the log and reconstruct the battle's progression
without re-deriving targeting from the live formation or assuming anything
about enemy order.

#### Scenario: Every recorded strike names its target
- **WHEN** a strike is recorded — a volley attack, an enemy counterattack, or
  a poison tick
- **THEN** the recorded exchange names both the combatant that struck and the
  combatant it acted on

#### Scenario: The log replays without formation assumptions
- **WHEN** a consumer replays the per-round log from a battle's starting state
- **THEN** every hit's target is known from the log alone, without re-deriving
  the frontmost survivor or assuming anything about formation order

#### Scenario: Visualizing from the log alone
- **WHEN** a renderer visualizes a battle from its log
- **THEN** it can attribute every hit to its named target without tracking the
  formation itself