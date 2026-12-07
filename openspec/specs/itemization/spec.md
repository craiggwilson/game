# itemization Specification

## Purpose

Defines the "Energy & Matter" itemization model: the archetypes that give each item its stat identity, the weight-capacity rule that constrains what may be equipped, and the energy pressure and stability modifiers an equipped loadout contributes to the character.

## Requirements

### Requirement: Items carry an archetype that shapes their stat identity
The system SHALL classify every item into an archetype, and each archetype SHALL contribute a characteristic profile of stability modifier, weight, and energy pressure to the equipped loadout. An archetype's profile is defined by the balance module, not hard-coded at the use site.

#### Scenario: A physical item anchors stability
- **WHEN** an equipped item has the physical archetype
- **THEN** it contributes a positive stability modifier and a weight, and little or no energy pressure

#### Scenario: A magic item is light but pressurized
- **WHEN** an equipped item has the magic/energy archetype
- **THEN** it contributes energy pressure and little weight, and little or no stability

#### Scenario: An artifact swings hard in both directions
- **WHEN** an equipped item has the artifact archetype
- **THEN** it contributes a large magnitude in both the stability and pressure dimensions, for better or worse, per its balance-defined profile

### Requirement: Equipping is limited by weight capacity
The system SHALL give the character a weight capacity and SHALL allow an item to be equipped only while the total weight of the equipped set stays within that capacity. The weight capacity SHALL scale with the character's stability.

#### Scenario: A loadout within capacity may be equipped
- **WHEN** the total weight of a candidate equipped set is at or below the character's weight capacity
- **THEN** the set is equippable

#### Scenario: An overweight loadout is rejected
- **WHEN** equipping an item would push the set's total weight above the character's weight capacity
- **THEN** the item cannot be equipped

#### Scenario: Higher stability raises capacity
- **WHEN** a character's stability increases
- **THEN** its weight capacity rises, allowing a heavier loadout

### Requirement: Equipped items contribute energy pressure
The system SHALL compute an energy-pressure value for the equipped loadout from the pressure contributed by its items, and SHALL expose that value for the corruption and uniqueness checks to fold into instability (see `stability-and-corruption`). Pressure is derived from equipped items only.

#### Scenario: A pressurized loadout reports positive pressure
- **WHEN** the equipped set contains items contributing energy pressure
- **THEN** the loadout's energy pressure is greater than zero

#### Scenario: An all-physical loadout carries no pressure
- **WHEN** the equipped set contributes no item energy pressure
- **THEN** the loadout's energy pressure is zero

### Requirement: The equipped loadout reports a net stability modifier
The system SHALL compute a net stability modifier for the equipped loadout by summing the stability modifiers contributed by its items, and SHALL expose it for the stability checks to fold into effective stability (see `stability-and-corruption`). The modifier may be negative.

#### Scenario: Physical gear raises net stability
- **WHEN** the equipped set contains stability-adding items
- **THEN** the loadout's net stability modifier is positive

#### Scenario: The net modifier can be negative
- **WHEN** the equipped set's stability reducers outweigh its stability adders
- **THEN** the loadout's net stability modifier is negative

### Requirement: Items can carry explicit stability effects
The system SHALL allow items to carry explicit stability effects, and the
stability effects of equipped items SHALL add to the loadout's net stability
modifier alongside the archetype profiles, so picked stability gear shifts the
effective stability used by the corruption comparison and the uniqueness
containment check.

#### Scenario: A stability effect shifts the corruption line
- **WHEN** an equipped item carries a stability effect
- **THEN** the loadout's net stability modifier includes it, and the corruption
  comparison uses the resulting effective stability

#### Scenario: Stability effects stack additively
- **WHEN** multiple equipped items carry stability effects
- **THEN** their contributions add to the net stability modifier

### Requirement: Matching item sets can grant an affinity bonus
The system SHALL allow an equipped set matching a defined affinity to grant a bonus, and SHALL define which affinities exist and what they grant in the balance module. An unmatched set grants nothing.

#### Scenario: A matched set grants its affinity bonus
- **WHEN** the equipped set satisfies a defined affinity
- **THEN** the bonus that affinity grants applies to the character

#### Scenario: An unmatched set grants no affinity bonus
- **WHEN** the equipped set satisfies no defined affinity
- **THEN** no affinity bonus applies