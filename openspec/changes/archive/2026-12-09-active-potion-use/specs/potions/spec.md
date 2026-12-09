# Spec Delta — potions

## Purpose

Defines the active-use potion layer: a belt of consumable potions distinct from
equipment, three starting effects (healing, purifying, potency buff), between-wave
use in the manage phase, an autobattle auto-drink policy gated by a config
setting, and the three acquisition sources — a starting kit, the reward lane,
and a sanctum shop.

## ADDED Requirements

### Requirement: The character carries potions on a potion belt
The system SHALL give the character a potion belt that carries a
balance-defined number of potions, counting each carried potion as one against
that capacity. Potions SHALL NOT occupy an equipment slot and SHALL NOT enter
the backpack's passive aura fold.

#### Scenario: The belt accepts potions up to its capacity
- **WHEN** the potion belt holds fewer potions than its capacity
- **THEN** another potion may be carried on the belt

#### Scenario: A full belt rejects further potions
- **WHEN** the belt holds its capacity in potions
- **THEN** a further potion cannot be carried

### Requirement: Potions are consumables with an effect
The system SHALL model a potion as a consumable with a typed effect and a use
count. Using a potion SHALL apply its effect and consume one use; a potion with
no uses remaining SHALL be removed from the belt. The starting effects are
healing (restores Health, capped at the maximum), purifying (cleanses the
corrupted state), and a potency buff (a temporary attack-power boost).

#### Scenario: Using a potion applies its effect and consumes a use
- **WHEN** a potion with uses remaining is used
- **THEN** its effect applies and its use count decreases by one

#### Scenario: A spent potion is removed
- **WHEN** a potion's last use is consumed
- **THEN** the potion is removed from the belt

#### Scenario: Healing is capped at maximum Health
- **WHEN** a healing potion is used at or above maximum Health, or would
  restore past maximum
- **THEN** Health does not exceed its maximum

#### Scenario: Purifying cleanses a corrupted character
- **WHEN** a purifying potion is used by a corrupted character
- **THEN** the corrupted state is removed by the existing purification rule

### Requirement: Potions can be used between waves
The system SHALL allow the player to use a carried potion between waves during
the manage phase, applying its effect to the run state (Health for healing, the
uniqueness state for purifying, the next battle's attack power for a potency
buff).

#### Scenario: A healing potion restores Health between waves
- **WHEN** a healing potion is used in the manage phase and Health is below
  maximum
- **THEN** Health increases up to its maximum and one use is consumed

#### Scenario: A purifying potion cleanses corruption between waves
- **WHEN** a purifying potion is used in the manage phase by a corrupted
  character
- **THEN** the corrupted state is removed and one use is consumed

### Requirement: The autobattler drinks a healing potion near death
The system SHALL, during battle and when the autobattle setting is enabled,
consume a carried healing potion before the enemy phase when the player's
Health falls below a balance-defined threshold, restoring Health and consuming
one use. The combat core SHALL remain deterministic; this policy is a pure
function of the battle state and the carried potions.

#### Scenario: A near-death player drinks
- **WHEN** the player's Health is below the auto-drink threshold at the start
  of the enemy phase and a healing potion is carried and autobattling is
  enabled
- **THEN** a healing potion is consumed and Health is restored before the
  enemy phase resolves

#### Scenario: No drink above the threshold or without a potion
- **WHEN** the player's Health is at or above the threshold, or no healing
  potion is carried, or autobattling is disabled
- **THEN** no potion is consumed

### Requirement: Autobattling is a config setting
The system SHALL expose autobattling as a config setting that governs the
auto-drink policy. Combat SHALL otherwise remain fully automatic in this
change; the setting is the seam for the deferred human-agency layer.

#### Scenario: Disabling autobattling suppresses auto-drink
- **WHEN** autobattling is disabled and the player falls below the auto-drink
  threshold
- **THEN** no potion is consumed automatically

### Requirement: Potions are acquired from a starting kit, the reward lane, and the sanctum shop
The system SHALL provide potions from three sources: a run begins with a small
fixed starting kit; potions SHALL be able to appear in the seeded reward offers
as a reward kind, preserving offer determinism over seed, wave, and unlocks; and
Artifact Shards SHALL be spendable on potions in the sanctum between runs.

#### Scenario: A run starts with a kit
- **WHEN** a new run begins
- **THEN** the potion belt holds the fixed starting kit

#### Scenario: Potions can be offered as rewards
- **WHEN** reward offers are generated and a potion offer is drawn
- **THEN** choosing it adds the potion to the belt, and the same seed, wave,
  and unlocks yield the same offers

#### Scenario: Shards buy potions in the sanctum
- **WHEN** a potion is purchased with an affordable shard balance
- **THEN** the potion is added to the carry and the balance decreases
