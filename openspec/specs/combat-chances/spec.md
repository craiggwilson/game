# combat-chances Specification

## Purpose

The seeded chance mechanics of the round-based battle: crit, dodge, stun, and
counterattack roll on the battle's seeded random stream in a fixed order for
both sides, so combat gains genre-common variance while a run stays
reproducible from its seed.

## Requirements

### Requirement: Chance rolls come from the battle's seeded stream
Every chance outcome SHALL roll on the battle's seeded random stream, in a
fixed order per exchange, so the same battle seed and inputs always produce
the same round-by-round outcome and different seeds can produce different
outcomes.

#### Scenario: The same seed replays the same fight
- **GIVEN** a battle constructed with a given seed, player state, and
  formation
- **WHEN** the battle is resolved
- **THEN** resolving again from the same seed and inputs produces an
  identical trace and result

#### Scenario: A different seed can vary the fight
- **WHEN** the same battle is resolved from a different seed with chances
  that can fire
- **THEN** the trace may differ in which exchanges the chances produced,
  while the rules governing them are unchanged

### Requirement: Chances come from the loadout and the wave's constants
The player's chances SHALL fold from the items it carries (specced in the
`item-combat` capability), and every enemy SHALL carry the formation's fixed
base chance profile from the balance constants — the same profile at every
wave, since wave generation stays a pure function of the wave index.

#### Scenario: The loadout feeds the player's chances
- **WHEN** the player carries chance-granting items
- **THEN** the player's chance profile reflects the fold of its carried items

#### Scenario: Every wave's foes carry the base profile
- **WHEN** any wave is generated
- **THEN** its enemies carry the same base chance profile, drawn from the
  balance constants rather than rolled or scaled

### Requirement: A crit scales a physical strike's damage
When a physical strike crits, the system SHALL scale that strike's power by
the attacker's crit damage before mitigation, and the recorded strike SHALL
carry the crit. Crits SHALL apply to both sides and to physical strikes
only: solar, lunar, and poison damage never crit — magic is magic; it hits
and is blunted by resistance.

#### Scenario: A physical crit lands extra damage
- **WHEN** a physical strike crits
- **THEN** the strike's power is scaled by the attacker's crit damage
  before resistance, shield, and Health are applied, and the logged strike
  is marked as a crit

#### Scenario: Magic never crits
- **WHEN** a solar or lunar strike resolves, whatever the attacker's crit
  chance
- **THEN** the strike deals unscaled damage and is never marked as a crit

#### Scenario: Poison ticks never crit
- **WHEN** a poison tick resolves
- **THEN** the tick deals its flat damage and is never marked as a crit

#### Scenario: No crit damage means no bonus
- **WHEN** a physical strike crits with no crit damage granted
- **THEN** the strike deals its unscaled damage and is still marked as a
  crit

### Requirement: A dodge nullifies a strike
When a strike rolls a dodge, the system SHALL nullify the strike: no damage
reaches Health or any shield, and the exchange is recorded as a dodge
naming both combatants. Dodging SHALL apply to both sides — the player
dodges enemy strikes and enemies dodge the player's strikes.

#### Scenario: The player dodges an enemy strike
- **WHEN** an enemy attack against the player rolls a dodge
- **THEN** the player loses no Health and no shield points, and the round's
  log records a dodge naming the attacker and the player

#### Scenario: An enemy dodges the volley
- **WHEN** a player volley attack rolls an enemy dodge
- **THEN** the enemy loses no Health and no shield points from that attack,
  and the round's log records a dodge naming the player and the enemy

### Requirement: A stun skips the stunned side's next attack phase
When a strike rolls a stun, the system SHALL mark the target stunned so it
skips its next attack phase — the player skips its next volley, an enemy its
next attack — and the mark is consumed by that phase. A stun SHALL NOT block
poison ticks, item effects, auto-drink, or essence on defeat.

#### Scenario: A stunned enemy skips its attack
- **WHEN** a player volley attack stuns a surviving enemy
- **THEN** that enemy fires no attack at the player in the next enemy phase,
  and the stun is consumed

#### Scenario: A stunned player skips its volley
- **WHEN** an enemy strike stuns the player
- **THEN** the player fires no volley in the next round, and the stun is
  consumed

#### Scenario: A stun does not stop poison
- **WHEN** a stunned combatant is also poisoned
- **THEN** its poison still ticks on schedule

### Requirement: A counterattack answers a strike that lands
When a strike lands on a combatant and that combatant's counterattack chance
fires, it SHALL immediately counter the attacker with one attack mitigated
like any strike and recorded as an ordinary strike. Countering SHALL apply
to both sides. A counter SHALL NOT roll crit, dodge, stun, or counter of its
own — counters never chain — and a dodged strike SHALL NOT counter.

#### Scenario: The player counters a landed strike
- **WHEN** an enemy strike hits the player and the player's counter chance
  fires
- **THEN** the player immediately counters that enemy, and the counter is
  recorded as a strike naming the player as its source

#### Scenario: An enemy counters a landed volley attack
- **WHEN** a player volley attack hits an enemy and that enemy's counter
  chance fires
- **THEN** the enemy immediately counters the player with its own attack,
  and the counter is recorded as a strike naming the enemy as its source

#### Scenario: A dodged strike draws no counter
- **WHEN** a strike is dodged
- **THEN** no counterattack occurs against the attacker

#### Scenario: Counters never chain
- **WHEN** a counterattack lands
- **THEN** the counter rolls no further chance outcomes, on either side