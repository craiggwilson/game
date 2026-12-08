# Spec Delta — itemization

## Purpose

Adds the set system: items belong to named sets, and an equipped set reaching
its completion threshold grants its set bonus alongside the affinity bonus.

## ADDED Requirements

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