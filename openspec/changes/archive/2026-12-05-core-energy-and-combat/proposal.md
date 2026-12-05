# Proposal

## Why

The game's identity is the Bloobiverse energy mechanic — energy signatures, the beam of light that makes a bloob unique, and the ever-present risk of corruption — not generic combat stats. These mechanics must be formalized as testable behavior and implemented headlessly in the core library before any visuals or content exist. This also validates the core/presentation split: everything here runs without a window.

## What Changes

- New capability `energy-signature`: a character's accumulated energy, how it grows through combat and items, and the Uniqueness threshold it eventually crosses.
- New capability `stability-and-corruption`: stability as the counter-force that keeps high energy controllable, corruption when energy outruns stability, and purification.
- New capability `combat-resolution`: deterministic auto-battle resolution where potency and defense are modified by the character's current energy state.
- Headless implementation in `crates/game` with unit tests; no rendering, no presentation changes.

## Capabilities

### New Capabilities

- `energy-signature`: Tracks a character's energy, its accumulation sources, and the Uniqueness threshold transition.
- `stability-and-corruption`: Tracks stability, the corruption state it prevents, and purification.
- `combat-resolution`: Resolves auto-battles from potency, defense, and energy state.

### Modified Capabilities

- (None)

## Impact

- `crates/game` — new components, systems, and tests.
- `openspec/brainstorming/mechanics_and_lore.md` — refined as mechanics are formalized.
- No changes to the presentation layer (`prototype`).
