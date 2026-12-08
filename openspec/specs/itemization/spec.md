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
The system SHALL give the character a weight capacity and SHALL cap the number
of items each equipment slot type may hold, and SHALL allow an item to be
equipped only while both constraints hold: the candidate's slot still has a
free position, and the total weight of the equipped set stays within the
weight capacity. Both limits SHALL be defined in the balance module.

#### Scenario: A loadout within capacity may be equipped
- **WHEN** the candidate's slot has a free position and the total weight of a
  candidate equipped set is at or below the character's weight capacity
- **THEN** the set is equippable

#### Scenario: An overweight loadout is rejected
- **WHEN** equipping an item would push the set's total weight above the
  character's weight capacity
- **THEN** the item cannot be equipped

#### Scenario: Higher stability raises capacity
- **WHEN** a character's stability increases
- **THEN** its weight capacity rises, allowing a heavier loadout

#### Scenario: A full slot rejects the item
- **WHEN** the candidate's slot type already holds its maximum number of
  items, even while the loadout is within weight capacity
- **THEN** the item cannot be equipped

#### Scenario: Slot limits are independent per slot type
- **WHEN** one slot type's capacity is reached
- **THEN** items of other slot types remain equippable subject to their own
  capacities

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

### Requirement: Items occupy equipment slots
The system SHALL assign every equipped item to exactly one equipment slot
from a defined slot set (helmet, body, boots, hand, ring, necklace), and
SHALL cap how many items each slot type may hold, with the caps defined in
the balance module. Hand items SHALL be interchangeable. An item's slot
assignment is content data defined with the item, not hard-coded at the use
site. Items carried in the backpack (see `backpack`) carry no slot.

#### Scenario: An item occupies its slot
- **WHEN** an item is equipped
- **THEN** it counts toward its slot type's capacity

#### Scenario: Hand and ring slots hold two items
- **WHEN** two hand items are equipped
- **THEN** both remain equipped and a third hand item is rejected

#### Scenario: Hand items are interchangeable
- **WHEN** any two hand items are equipped
- **THEN** they occupy the hand slots regardless of any left or right
  distinction

#### Scenario: Slot capacities come from balance
- **WHEN** a slot's capacity is consulted
- **THEN** it comes from the balance module's defined cap, not a use-site
  constant

#### Scenario: A carried item occupies no slot
- **WHEN** an item is carried in the backpack
- **THEN** it occupies no equipment slot and counts toward no slot capacity

### Requirement: Two-handed items occupy both hand slots
The system SHALL allow an item to be marked two-handed. A two-handed hand
item SHALL occupy both hand slots: it is equippable only while both hand
positions are free, and while it is equipped no other hand item may be
equipped. Hand occupancy SHALL be counted in slot positions, with a
two-handed item counting as two.

#### Scenario: A two-handed item blocks the other hand
- **WHEN** a two-handed item is equipped
- **THEN** the other hand position is occupied and a one-handed hand item
  is rejected

#### Scenario: Two-handed and dual-wield are alternatives
- **WHEN** both hand positions are free
- **THEN** either one two-handed item or two one-handed hand items may be
  equipped, but not a mix of the two

#### Scenario: A two-handed item is rejected against a filled hand
- **WHEN** a hand position is already occupied and a two-handed item would
  be equipped
- **THEN** the two-handed item cannot be equipped

### Requirement: Equipped item sets grant set bonuses
The system SHALL organize items into named sets; every item SHALL belong to
exactly one set. Each equipped set reaching its completion threshold SHALL
grant its set bonus, folded into the character's aggregation points. Set
definitions SHALL be catalog content data, and set completion SHALL count
equipped items only. A single-item set (no threshold) grants no bonus — its
member item's effects are its power.

#### Scenario: A set at threshold grants its bonus
- **WHEN** enough items of a set are equipped to meet its threshold
- **THEN** the set's bonus applies to the character

#### Scenario: A set below threshold grants nothing
- **WHEN** fewer items of a set are equipped than its threshold
- **THEN** the set grants no bonus

#### Scenario: Multiple sets can be active
- **WHEN** the equipped items complete two or more sets
- **THEN** each completed set's bonus applies

#### Scenario: A single-item set grants no set bonus
- **WHEN** the member of a single-item set is equipped
- **THEN** no set bonus applies from it, and the item's own effects are its
  power

#### Scenario: Carried items do not complete sets
- **WHEN** a set's items are carried in the backpack rather than equipped
- **THEN** they do not count toward that set's completion
