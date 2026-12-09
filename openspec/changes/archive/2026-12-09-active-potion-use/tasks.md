# Tasks

Builds on `persistent-health` (land that first — between-wave healing is a
no-op until Health carries across waves). Sequenced so the shop (1.6) is last
and is the first thing to cut if scope grows.

## 1. Core: the potion layer (crates/game)

- [x] 1.1 A potions module: `PotionId` enum (healing, purifying, potency) with
  compile-time-anchor definitions (effect + shard cost), a `PotionBelt` carry
  (count-capped, balance constant `POTION_BELT_CAPACITY` start 3), and pure
  use rules (apply effect, consume a use, remove when spent). Healing restores
  Health capped at max; purifying reuses `rules::purify`; the potency buff adds
  a rest-of-battle attack-power bonus.
- [x] 1.2 Belt on the run state: both frontends' run carries a potion belt; the
  starting kit is granted at run start (like a starting perk).
- [x] 1.3 Reward lane: a `RewardKind::Potion` joining the seeded offers;
  `offer_rewards` can draw potion offers; determinism over (seed, wave,
  unlocks) holds; choosing a potion offer adds it to the belt (routing when the
  belt is full is defined — likely left behind, mirroring the pack rule).
- [x] 1.4 In-combat auto-drink: a pure policy in the combat core — before the
  enemy phase, if Health is below the auto-drink threshold and a healing potion
  is carried and autobattling is enabled, consume one and restore Health.
  Inserted into the round loop; the core stays deterministic. Balance constant
  `AUTO_DRINK_HEALTH_PERMILLES`.
- [x] 1.5 Autobattle config setting: a flag on the run/frontend governing the
  auto-drink policy; combat stays fully auto.
- [x] 1.6 Sanctum shop *(last — first to cut if scope grows)*: spend shards on
  potions between runs, extending the meta spend; potions purchasable
  repeatedly. Text-example spend-menu integration.
- [x] 1.7 Between-wave use: the manage phase gains a potion-use step (heal /
  purify / buff) in both frontends.

## 2. Tests

- [x] 2.1 Belt capacity (accepts up to cap, rejects beyond); use consumes a
  use and removes a spent potion; healing caps at max; purifying cleanses a
  corrupted character via the existing rule; the potency buff raises attack
  power for the battle.
- [x] 2.2 Auto-drink: drinks below the threshold before the enemy phase, skips
  at/above the threshold, skips with no potion, skips with autobattling off;
  determinism holds (same state + potions → same outcome).
- [x] 2.3 Reward lane: a potion can be offered; identical (seed, wave, unlocks)
  yields identical offers; picking a potion offer adds it to the belt.
- [x] 2.4 Shop: an affordable purchase debits shards and adds a potion;
  unaffordable is refused; potions are repeatable; unlocks stay once-each.
- [x] 2.5 The existing core + example tests stay green — list any legitimate
  adjustments (the `offer_rewards` pool change and run-state belt field touch
  callers).

## 3. Docs

- [x] 3.1 Update `openspec/brainstorming/` (game_design roadmap, mechanics_and_lore
  potion/trigger notes) to reflect shipped potions; note the deferred human-agency
  layer (steppable combat, target selection, retreating, auto-throwing) remains.
