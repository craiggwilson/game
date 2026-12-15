# item-combat Specification

## Purpose

Defines how equipped items affect round-based combat: the automatic and
conditional trigger model for item effects, and the shield-rebuild,
poison-source, stat-modifier, and attack-granting effects an item can carry.

## Requirements

### Requirement: Item combat effects resolve automatically each round
The system SHALL resolve equipped items' combat effects once per round without
player input. An effect that declares a trigger condition SHALL fire only in
rounds where that condition holds; an effect with no condition SHALL fire every
round.

#### Scenario: An unconditional effect fires every round
- **WHEN** a round resolves and an equipped item carries an effect with no
  trigger condition
- **THEN** that effect resolves during the round without any player action

#### Scenario: A conditional effect fires when its condition holds
- **WHEN** an equipped rebuild effect is gated on the physical shield being
  below a threshold and that shield is below the threshold
- **THEN** the rebuild resolves this round

#### Scenario: A conditional effect does not fire when its condition fails
- **WHEN** an equipped rebuild effect is gated on the physical shield being
  below a threshold and that shield is not below the threshold
- **THEN** the rebuild does not resolve this round

#### Scenario: An item without combat effects is inert
- **WHEN** the player's equipped items carry no combat effects
- **THEN** the battle resolves exactly as it would without those items

### Requirement: A shield-rebuild effect restores a depleted shield
The system SHALL allow a shield-rebuild effect to restore a depleted shield
toward its maximum, never exceeding it, targeting either the physical or the
magical shield.

#### Scenario: Rebuild restores a partially depleted shield
- **WHEN** a shield-rebuild effect resolves against a combatant whose targeted
  shield is below its maximum
- **THEN** the shield is restored toward its maximum without exceeding it

#### Scenario: Rebuild never exceeds the maximum
- **WHEN** a shield-rebuild effect resolves against a combatant whose targeted
  shield is already at its maximum
- **THEN** the shield remains at its maximum

### Requirement: A poison-application effect provides the player's poison source
The system SHALL allow a poison-application effect to apply a poison status to
a target enemy, giving the player an item-driven poison source. The applied
poison SHALL follow the standard poison rules, ticking Health past both shields
until it expires or is cleansed.

#### Scenario: A poison item poisons an enemy
- **WHEN** a poison-application effect resolves against an enemy
- **THEN** the enemy gains an active poison status

#### Scenario: Applied poison ticks the enemy
- **WHEN** an enemy poisoned by an item effect begins a subsequent round
- **THEN** the poison deals damage to the enemy's Health

### Requirement: A stat-modifier effect alters combat stats while equipped
The system SHALL allow a stat-modifier effect to grant the player a passive
bonus while the item is equipped — increased attack potency and/or reduced
damage of a given type — and SHALL apply that bonus to the player's combat
resolution.

#### Scenario: A potency modifier raises attack power
- **WHEN** the player has an equipped item granting a potency bonus
- **THEN** the player's attacks deal more damage than they would without it

#### Scenario: A resistance modifier reduces incoming damage
- **WHEN** the player has an equipped item granting resistance to a damage type
- **THEN** incoming damage of that type is reduced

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

### Requirement: An attack-granting effect adds to the player's loadout
The system SHALL allow an attack-granting effect to add an attack of a given
damage type to the player's loadout, and the granted attack SHALL fire with the
player's round volley.

#### Scenario: A granted attack joins the volley
- **WHEN** the player has an equipped item granting an attack and a round
  resolves
- **THEN** the granted attack fires as part of the player's volley

#### Scenario: A granted attack counters an immunity
- **WHEN** an enemy is immune to the player's base damage type and the player
  has a granted attack of a different type
- **THEN** the granted attack can still damage that enemy