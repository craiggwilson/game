# Spec Delta — itemization

## Purpose

Defines the stability a loadout contributes beyond archetype profiles:
explicit stability effects on items, folded into the net stability modifier
that drives the corruption comparison and uniqueness containment.

## ADDED Requirements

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