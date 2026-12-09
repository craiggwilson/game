## Why

The core already defers this in its own words: `battle.rs` notes that
*"triggered effects are equipped-only... triggering from the pack joins the
active-use inventory pass"* — an "active-use inventory pass" that has never
been built. `game_design.md` has parked "active potion use" as its own
follow-up since the backpack shipped. Carried trigger items (e.g. the
Plaguecharm poison) are therefore dormant: they fold as a passive aura but can
never actively fire.

Craig (2026-12-08), choosing the next change: **active potion use**, with the
shape settled in follow-up answers — potions usable **between phases and in
battle**, autobattling becoming **a config setting** rather than the only mode,
an autobattle policy of **auto-consuming a healing potion when death is almost
upon us**, and Health **persisting across waves** (grounded separately as
`persistent-health`, which this builds on so between-wave healing means
something). Potions come from **all three sources**: the reward lane, a run's
starting kit, and a sanctum shop.

This is the first piece of the combat-agency layer Craig sketched (potions
first; choosing a target and retreating are later expansions, noted in
`game_design.md` but deliberately not built here).

## What Changes

- **A potion concept**: a consumable, distinct from equipment. A potion is a
  typed definition (like a relic or perk) with an effect and a use count; it
  rides a dedicated **potion belt** (a small balance-capped carry space) rather
  than a body slot or the backpack's aura fold.
- **Three effects to start**: **healing** (restores Health, capped at max),
  **purifying** (cleanses the corrupted state, reusing the existing
  purification rule), and a **potency buff** (a temporary attack-power boost).
- **Between-wave use**: the manage phase gains a potion-use step — heal (now
  meaningful under persistent Health) and purify (corruption persists between
  fights).
- **In-combat auto-drink**: during battle the autobattler consumes a healing
  potion when the player's Health falls below a balance-defined threshold, so a
  near-death player drinks instead of dying. Inserted into the existing round
  loop; the combat core stays deterministic.
- **Autobattling becomes a setting**: a config flag governs the auto-drink
  policy (and gates the future human-agency layer). Combat stays fully auto for
  now; human in-battle agency is the deferred Phase 2.
- **Three acquisition sources**: a small **starting kit** each run begins with,
  **potions in the reward lane** (a new reward kind joining the seeded offers,
  determinism preserved), and a **sanctum shop** spending Artifact Shards on
  potions between runs.
- **Spec deltas**: a new `potions` capability, and `meta-progression` MODIFIED
  — shards also spend on potions between runs.

## Out of Scope

- **Human in-battle agency / steppable combat** — Phase 2. Choosing which enemy
  to attack and retreating join the agency layer later (noted in
  `game_design.md`); this change keeps combat a deterministic auto-resolve.
- **Auto-*throwing* offensive consumables** — Craig flagged that an autobattle
  policy for throwing a consumable at an enemy has no obvious rule and will take
  extra effort; deferred.
- **Persistent Health itself** — grounded in `persistent-health`; this change
  assumes it and builds the recovery items on top.
- **Making carried trigger items actively usable** — the Plaguecharm-style
  "trigger from the pack" belongs to the same active-use layer but is not forced
  into this first cut; potions are the shipped slice.
