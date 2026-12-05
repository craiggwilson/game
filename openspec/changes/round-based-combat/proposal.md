# Proposal

## Why

Combat is currently a single instant resolution: one potency-vs-defense comparison decides a whole encounter, with no rounds, no Health damage, and no way to face more than one enemy. That resolves a lone clash but can't express the game's core fantasy — standing against a swarm while your energy and corruption state swing each exchange. This change adds the sustained, round-based battle loop (one player vs N enemies) on top of the mechanics we already have: `Health` becomes meaningful, the energy factor and corruption bonus apply every round, and item rot happens in real time.

## What Changes

- New capability `round-based-combat`: a round-based battle between a single player and a formation of N enemies, where each round the player strikes the frontmost enemy and every survivor strikes back.
- Damage reuses the existing breakthrough comparison: the margin by which effective potency exceeds effective defense IS the damage (with a chip floor so battles always progress).
- `Health` (currently a regen-only placeholder) becomes the whittle-down resource; enemies are removed at 0, the player loses at 0.
- The energy/stability/corruption state machine ticks once per round, so corruption bonuses and item degradation are visible per exchange.
- Headless implementation in `crates/game` with unit tests; no rendering. A future presentation layer renders the round-by-round data this produces.

## Capabilities

### New Capabilities

- `round-based-combat`: the sustained 1-vs-N battle loop — rounds, formation/targeting, damage, elimination, per-round energy tick, win/loss, and rewards.

### Modified Capabilities

- (None — the existing instant `combat-resolution` stays as the single-clash primitive; see design.md for how the two relate.)

## Impact

- `crates/game` — new battle data model, resolution functions, ECS systems, balance constants, tests, and simulation harness.
- `openspec/brainstorming/mechanics_and_lore.md` — updated with the battle loop.
- No presentation changes; `prototype/` untouched.