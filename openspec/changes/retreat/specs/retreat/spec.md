# Spec Delta — retreat

## Purpose

Defines retreating from a fight: the player may withdraw between rounds, the
run continues with its attrition and earned essence intact while the wave's
reward is forfeit, and the option is bounded to one use per run.

## ADDED Requirements

### Requirement: The player may retreat from a fight between rounds
The system SHALL allow the player to retreat while a battle is between rounds,
ending the battle as retreated so no further rounds resolve. Retreat is
reachable in both autobattle settings through the between-round agency seam.

#### Scenario: Retreating ends the battle
- **WHEN** the player retreats while a battle is between rounds
- **THEN** the battle ends as retreated and no further rounds resolve

### Requirement: Retreating keeps the run alive
The system SHALL continue the run after a retreat: Health carries over as it
stood after the last resolved round, essence earned before the retreat is
kept, the retreated wave presents no reward choice, the wave counter advances,
and the next wave begins.

#### Scenario: A retreated wave carries no reward
- **WHEN** a wave ends by retreat
- **THEN** the run proceeds to the next wave without a reward choice

#### Scenario: Attrition and earned essence carry through the retreat
- **WHEN** a retreat ends a fight
- **THEN** the player's Health is what the last resolved round left and
  essence earned before the retreat is kept

### Requirement: Retreat is available at most once per run
The system SHALL track the run's retreat as spent once it is used, and SHALL
refuse any further retreat for the rest of that run.

#### Scenario: A second retreat is refused
- **WHEN** the player attempts to retreat after the run's retreat is spent
- **THEN** the refusal leaves the battle and the run unchanged

### Requirement: Retreat is a human decision, never automatic
The system SHALL provide no automatic retreat policy in either autobattle
setting: a retreat happens only when the player chooses it.

#### Scenario: Autobattling never retreats on its own
- **WHEN** a battle auto-resolves in either setting
- **THEN** no retreat occurs unless the player chose it