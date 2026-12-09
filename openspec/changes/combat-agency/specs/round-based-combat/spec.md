# Spec Delta — round-based-combat

## MODIFIED Requirements

### Requirement: The player's loadout strikes each round
The system SHALL have the player fire its entire attack loadout each round,
each attack targeting the frontmost surviving enemy at the moment it resolves —
unless a designated target stands, in which case the volley targets the
designated enemy — so that a kill carries the rest of the volley onto the next
frontmost survivor.

#### Scenario: The frontmost enemy is targeted
- **WHEN** a round begins with at least one enemy surviving and no designated
  target stands
- **THEN** every attack in the player's loadout fires, each against the
  frontmost surviving enemy at that moment

#### Scenario: A kill carries the volley onto the next enemy
- **WHEN** an attack in the player's volley defeats its current target
- **THEN** the next attack in the same volley targets the next frontmost
  survivor

#### Scenario: A designated target redirects the volley
- **WHEN** a round resolves while a designated enemy stands
- **THEN** every attack in the player's loadout targets the designated enemy

#### Scenario: A fallen designation falls back to the frontmost
- **WHEN** the designated enemy does not stand at the moment the volley
  resolves
- **THEN** the volley targets the frontmost surviving enemy