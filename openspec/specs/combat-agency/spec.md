# combat-agency Specification

## Purpose

Defines the human in-battle agency layer: combat resolves as individually
steppable rounds, the player may designate the target of their volley between
rounds, drink potions between rounds, and fire a carried item's triggered
effect between rounds, and the autobattle config setting gates the layer — on
means automatic rounds with pause-and-queue potion access, off means stepping
with human agency.

## Requirements

### Requirement: Battles are steppable round by round
The system SHALL resolve a battle as a sequence of individually resolvable
rounds. Stepping a battle round by round SHALL produce the same round-by-round
trace and result as resolving the whole battle at once, so the combat core
stays deterministic and frontends can interleave player actions between rounds.

#### Scenario: Stepping matches a full resolution
- **WHEN** a battle is stepped round by round and the same battle is resolved
  whole from the same starting state
- **THEN** both produce the same trace and the same result

#### Scenario: The stepper knows when the battle ends
- **WHEN** a round resolves
- **THEN** the resolver reports whether the battle is ongoing, won, lost, or
  stalemate-bound, so a stepper stops at the right round

### Requirement: The player designates a target between rounds
The system SHALL, while the agency layer is active, allow the player to
designate a standing enemy as the target of their volley between rounds. The
designation SHALL persist across rounds until the designated enemy falls or the
designation is cleared, and SHALL redirect the player's own strikes only —
triggered item effects keep their own targeting.

#### Scenario: A designation redirects the next round
- **WHEN** the player designates a standing enemy and the next round resolves
- **THEN** the player's volley targets the designated enemy

#### Scenario: A designation persists across rounds
- **WHEN** a round resolves without the designation being changed or the
  designated enemy falling
- **THEN** the next round's volley targets the same designated enemy

#### Scenario: A fallen designation clears to the auto rule
- **WHEN** the designated enemy is defeated
- **THEN** subsequent volleys target the frontmost surviving enemy

### Requirement: The player drinks potions between rounds
The system SHALL, while the agency layer is active, allow the player to use a
carried potion between rounds during battle, applying its effect to the battle
state: healing restores Health capped at its maximum, purifying cleanses the
corrupted state, and a potency buff raises the player's attack power for the
rest of the battle.

#### Scenario: A healing potion is drunk between rounds
- **WHEN** the player drinks a healing potion between rounds below maximum
  Health
- **THEN** Health is restored up to its maximum and one use is consumed

#### Scenario: A potency buff applies for the rest of the battle
- **WHEN** the player readies a potency potion between rounds
- **THEN** the player's attacks gain the buff for the remaining rounds of this
  battle, and the buff does not carry into the next battle

### Requirement: The player queues a potion during autobattling
The system SHALL, while the autobattle setting is enabled, allow the player to
pause the battle between rounds and queue one potion from the belt. At most one
potion SHALL be queued at a time; queuing while one is already queued SHALL be
refused, leaving the belt and the existing queue unchanged.

#### Scenario: Queuing while a potion is queued is refused
- **WHEN** the player queues a potion while one is already queued
- **THEN** the refusal leaves the belt and the existing queue unchanged

### Requirement: A queued potion applies on the character's next turn
A queued potion SHALL be consumed and SHALL apply at the start of the
character's next turn — before the player's strike phase — so a ready potency
buff colors that turn's volley, a heal lands before the attack, and a
purification cleanses before the round's state tick. The auto-drink policy
SHALL keep running while autobattling is enabled.

#### Scenario: A queued potion applies on the next turn
- **WHEN** the player queues a potion during a pause and the next round
  resolves
- **THEN** the potion's effect applies at the start of the character's turn in
  that round, before the player's strikes

#### Scenario: A queued heal lifts Health above the auto-drink threshold
- **WHEN** a queued healing potion applies and Health rises to or above the
  auto-drink threshold
- **THEN** the auto-drink policy does not fire for that round

### Requirement: The autobattle setting gates the stepping agency layer
The system SHALL gate the stepping agency layer on the autobattle config
setting: with the setting enabled, battles SHALL resolve automatically with the
auto-drink policy running, designations ignored, and potion access through the
pause-and-queue mechanic; with the setting disabled, battles SHALL step with
the player designating targets and using potions immediately between rounds,
and the auto-drink policy SHALL be suppressed.

#### Scenario: The setting on keeps combat automatic with queued potions
- **WHEN** autobattling is enabled
- **THEN** the battle resolves without stepping, designations are ignored, and
  potions are reachable by pausing and queuing

#### Scenario: The setting off opens the stepping agency layer
- **WHEN** autobattling is disabled
- **THEN** rounds step for player actions between them, potions apply
  immediately, and no potion is consumed automatically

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