# Spec Delta — round-based-combat

## MODIFIED Requirements

### Requirement: Battles proceed in rounds against a formation
The system SHALL resolve a battle as a sequence of rounds between a single player and a formation of N enemies, and SHALL end when all enemies are defeated (victory), the player's Health reaches 0 (defeat), or the player retreats (retreating is specced in the `retreat` capability).

#### Scenario: Victory clears the formation
- **WHEN** every enemy in the formation has been defeated
- **THEN** the battle ends in victory

#### Scenario: Defeat at zero Health
- **WHEN** the player's Health reaches 0
- **THEN** the battle ends in defeat

#### Scenario: Retreat ends the battle early
- **WHEN** the player retreats while the battle is between rounds
- **THEN** the battle ends as retreated, with neither side eliminated