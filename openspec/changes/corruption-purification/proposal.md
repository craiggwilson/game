## Why

Wave progression is validated, but corruption never engages in real runs: at
the frontends' base stability of 100, Uniqueness (signature threshold 100)
fires before the corruption margin (stability + 20), and both state transitions
only fire from `Blank` — so once the player turns Unique, corruption is
unreachable for the rest of the run. The 2026-12-07 direction: **corruption
must be a live threat — something the player watches and balances.** The core
already has the corruption rules (potency bonus, permanent degradation, loss of
control) and a `purify` rule, but nothing triggers purification and there is no
picked stability lever, so nothing lets a player manage the line.

## What Changes

- Adds **purification items**: a new `EffectKind::Purify` — an equipped
  purification charm automatically purifies corruption during state
  progression (after degradation, before the uniqueness check). The energy
  signature is untouched; degradation already paid stays paid.
- Adds **stability effects**: a new `EffectKind::Stability(i32)` folded into
  the loadout's net stability modifier — a picked stability lever for builds
  that walk the corruption line instead of carrying a charm.
- **Makes corruption live**: the frontends' base stability drops (100 → a tuned
  value below 80), putting the corruption margin under the uniqueness
  threshold so corruption fires first. Uniqueness becomes something earned —
  purified through a charm at the right moment, or never corrupted via
  stability gear.
- **Extends the cycling drop roster** (five items → seven) with the charm and
  a stability item, so both mechanics are exercised in real runs.
- Retunes for the tighter run: weight capacity scales with base stability
  (`10 + base/10`), so lower stability also means less carrying room.

## Out of Scope

- **Reward choice (pick 1-of-N).** Drops stay scripted and auto-equipped; the
  new effects join the offer pool in the next change.
- **No consumable inventory or use counts.** Charms are equipped passives;
  consumable semantics return with reward choice if wanted.
- **No combat RNG** (crit/dodge/stun/counter/luck) — deferred by the
  2026-12-07 direction.
- **No repair, Artifact Shards, or new affinities** — parked in
  `brainstorming/rewards.md`.
- **No changes to corruption behavior** (potency bonus, degradation rates,
  loss of control) **or to wave generation mechanics** — tuning only.
- The existing 95 tests must pass untouched; the new effect kinds, the
  stability fold, and the purification hook are additive.