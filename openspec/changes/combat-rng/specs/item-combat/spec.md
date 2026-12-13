# Spec Delta

## ADDED Requirements

### Requirement: Chance effects shape the player's chances while carried
The system SHALL allow chance effects — crit chance, crit damage, dodge,
stun chance, counterattack chance, and luck — to passively fold into the
player's chance profile while the item is equipped or carried in the pack,
the same fold resistances take, and SHALL apply that profile to combat
resolution and reward offer generation.

#### Scenario: A chance item feeds combat resolution
- **WHEN** the player carries an item granting a combat chance while
  equipped or in the pack
- **THEN** the battle resolves with that chance folded into the player's
  chance profile

#### Scenario: Luck feeds offer generation
- **WHEN** the player carries an item granting luck
- **THEN** the run's offer generation uses the loadout's total luck

#### Scenario: A zero chance profile rolls nothing of the player's
- **WHEN** the player's loadout grants no chance effects
- **THEN** the player's combat chances are zero and none of the player's
  chance outcomes can fire (the enemies' base profile is unaffected)