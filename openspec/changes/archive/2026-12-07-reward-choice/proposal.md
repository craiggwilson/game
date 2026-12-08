## Why

The `combat-resolution` spec already requires it — "when an encounter is won
in a run, the game presents a choice of rewards rather than always granting
the same one" — but the implementation grants a scripted, cycling roster and
auto-equips it. The spec's scenario is unimplemented, and the choice is the
last scripted piece of the designed core loop (fight → win → **choose** →
grow). Craig confirmed the shape on 2026-12-07: pick 1-of-3 every wave,
rarity tiers shaping the pool, milestones presenting better tiers, some
milestones offering innate abilities. Power comes from items and rewards, not
levels.

## What Changes

- Adds a **`reward` module to the `game` core**: seeded offer generation —
  the first RNG in the core, a tiny in-house PRNG (no new dependency) — plus
  the offer pool with rarity tiers and the milestone rules. Offers are a pure
  function of the run seed and the wave index; wave generation stays
  RNG-free.
- Adds **innate abilities**: permanent grants that are not items — no weight,
  no condition, never degraded — presented as reward options at some
  milestones, folded into the existing potency and stability aggregation
  points.
- **Both frontends present the choice**: the text example auto-picks
  deterministically (first offer that fits weight capacity, else the first);
  the Bevy prototype gets a reward phase with keys 1/2/3. The scripted drop
  roster is replaced by generated offers.
- Chosen items apply through the **existing weight-capacity check**; an
  over-capacity pick is left behind, as drops always were.

## Out of Scope

- **No luck stat.** Offer quality is tier-based for now; luck (better offers)
  joins when a stat system exists — combat RNG stays deferred per the
  2026-12-07 direction.
- **No configurable seed.** Fixed seeds per frontend keep runs reproducible;
  seed input is a later change.
- **No pool expansion.** The pool is the existing seven items plus innate
  abilities; more items are a content follow-up the choice mechanics now
  support.
- **No changes to wave generation** (stays RNG-free), combat math,
  itemization rules, or corruption behavior — the existing 100 tests pass
  untouched; the new module and innate fold are additive.