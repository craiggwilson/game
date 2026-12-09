## Why

Every run is a fresh Blank: signature, Uniqueness, innates, even item
condition all reset at death. Craig (2026-12-08): this is a roguelite —
"making progress should provide rewards that live with the character/save
slot." The lore already wrote the meta layer: **Artifact Shards** ("rare,
dangerous fragments that change your Main Concept") have been parked since
`rewards.md` §6.3, and **eras** (Era 6 corruption, Era 8 ocean) are world
structure waiting to be discovered. This change gives both mechanics: deep
runs discover shards, shards spend on permanent unlocks between runs.

Exploration settled the shape with Craig (2026-12-08): death resets the
character (classic roguelite), **discovery feeds currency** (shards), and v1
ships two unlock lanes — **discovered relics join the offer pool** and
**starting perks ride the existing innate machinery**. Characters are v2.

## What Changes

- **A save slot** (core plain data, one slot in v1): shard balance plus
  unlocked relics and perks, persisted between runs by the text example.
- **Artifact Shards earned by depth**: a pure function of waves reached —
  first shard at wave 8, one every 4 waves after (balance constants). A
  typical current-arc run (~12 waves) earns ~2, bootstrapping the meta.
- **Six era relics** — new item definitions, each its own single-item set
  (the item's effects *are* the set): Era-flavored powerhouses that are
  never offered until discovered, then join the milestone pool. The base
  42-item pool is untouched.
- **Three starting perks** — the existing innate abilities (Dawnmark,
  Stillheart, Emberstone) unlockable as run-start choices, folding through
  the existing innate potency/stability aggregation. No new math path.
- **A sanctum loop in the text example**: run → defeat → summary → spend
  shards and choose a perk → next run, looping until quit. The prototype
  follows in a later change.
- **Spec deltas**: a new `meta-progression` capability, and
  `reward-choice` MODIFIED — offers become a pure function of seed + wave +
  unlocked relics, keeping the determinism guarantee.

## Out of Scope

- **Characters** (selectable starting identities / Main Concepts) — v2,
  once the spend screen and unlock catalog exist to hang them from.
- **Era-stratified waves** — relics *belong* to eras as flavor; runs do not
  descend through era strata in this change.
- **Multiple save slots, prototype integration, disk-format stability** —
  v1 is one slot and one file; the prototype reads the shape later.
- **No new effect kinds or set-bonus shapes** — relics use the seven
  existing `EffectKind`s; perks use the innate fold. Schema discipline
  holds.
- **No balance retune** of the existing catalog — the first run on a fresh
  save is byte-identical to today's arc.