# Proposal

## Why

Combat is currently a single instant resolution: one potency-vs-defense comparison decides a whole encounter, with no rounds, no Health damage, no way to face more than one enemy, and no distinct attack types. That resolves a lone clash but can't express the game's core fantasy — standing against a swarm while your energy, corruption, and loadout choices swing each exchange. This change reworks combat into a sustained round-based system (one player vs N enemies) with a depletable physical shield and typed damage, so preparation and counterplay matter.

## What Changes

- New capability `round-based-combat`: sustained rounds between the player and a formation of N enemies drawn from per-enemy stat tables; each round the player fires its whole loadout at the frontmost enemies and every survivor fires its loadout back; each defeated enemy immediately grants essence (the player's signature can shift mid-battle); win/loss and a per-round energy tick.
- New capability `shield-defense`: a physical shield that absorbs physical damage before Health, with overflow past a broken shield carrying into Health, and a rebuild hook.
- New capability `damage-types`: physical, solar, lunar, and poison damage; physical targets the physical shield, solar/lunar land on Health directly; poison is damage-over-time that bypasses shields; per-type resistance, immunity, and vulnerability.
- Enemies are built from per-enemy stat tables (potency, physical shield, Health, resistances, attack loadout, innate abilities, essence reward); the player's poison is item-driven only, but enemies can innately apply poison or other typed damage.
- `Health` (currently a regen-only placeholder) becomes the whittle-down resource; the physical shield is the first line of defense.
- Headless implementation in `crates/game` with unit tests; no rendering. A future presentation layer renders the round-by-round data this produces.

## Capabilities

### New Capabilities

- `round-based-combat`: the sustained 1-vs-N round loop — rounds, frontmost targeting, player-first order, swarm counterattacks, per-enemy essence rewards, win/loss, and the per-round energy tick.
- `shield-defense`: a depletable physical shield, overflow into Health, and the rebuild hook.
- `damage-types`: the physical/solar/lunar/poison type list, type-to-shield/Health mapping, per-type resistance/immunity/vulnerability, and poison damage-over-time.

### Modified Capabilities

- (None — the existing instant `combat-resolution` stays as the single-clash primitive; see design.md for how the two relate.)

## Impact

- `crates/game` — new combat data model, damage/shield resolution, round-loop systems, ECS integration, balance constants, tests, and the simulation harness.
- `openspec/brainstorming/mechanics_and_lore.md` — updated with the combat model.
- No presentation changes; `prototype/` untouched.