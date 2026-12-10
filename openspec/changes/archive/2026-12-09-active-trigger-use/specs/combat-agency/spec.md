# Spec Delta — combat-agency

## ADDED Requirements

### Requirement: The player fires a carried item's triggered effect between rounds
The system SHALL, while the agency layer is active, allow the player to fire one
carried item's triggered effect between rounds, applying it immediately with the
effect's own targeting: a poison-application effect poisons the frontmost
surviving enemy, and a shield-rebuild effect restores the player's targeted
shield toward its maximum. Equipped items' triggered effects SHALL continue to
resolve automatically each round, unchanged by active use.

#### Scenario: Firing a carried poison effect
- **WHEN** the player fires a carried poison-application item between rounds
- **THEN** the frontmost surviving enemy gains an active poison status

#### Scenario: Firing a carried rebuild effect
- **WHEN** the player fires a carried shield-rebuild item between rounds
- **THEN** the player's targeted shield is restored toward its maximum

#### Scenario: An equipped trigger still resolves automatically
- **WHEN** a round resolves and an equipped item carries a triggered effect
  whose condition holds
- **THEN** that effect fires in the round's item phase, as active use does not
  change it

### Requirement: Active trigger use requires a carried triggered effect
The system SHALL allow a carried item to be fired only when it carries a
triggered effect, and SHALL refuse firing a carried item without one, leaving
the battle unchanged.

#### Scenario: A carried item without a triggered effect is refused
- **WHEN** the player fires a carried item that carries no triggered effect
- **THEN** the refusal leaves the battle and the pack unchanged