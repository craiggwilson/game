## Why

Craig's catalog requirement (2026-12-07): **hundreds-to-thousands of items,
organized into sets** — every item belongs to a set, some sets are
single-item super-rare powerhouses whose unique power *is* the set, items are
each somewhat unique (overlap acceptable), and sets target varying
playstyles/builds with unique bonuses. The settled format decisions
(`brainstorming/rewards.md` §7): **Rust definitions** (no data-file loader)
and **purely random offers** (the reward-choice determinism guarantee stays
untouched). The current model — 8 hand-built items, one hardcoded affinity —
caps out at a handful; this change builds the architecture that scales, with
a demo catalog proving the path.

## What Changes

- **A set system**: `SetId` enum, a catalog module with set definitions
  (threshold + bonus), and every item belonging to exactly one set.
- **Set bonuses generalize the affinity mechanic**: an equipped set reaching
  its completion threshold grants its bonus, folded into the existing
  aggregation points. Bonus shapes v1: **Potency, Stability, Resistance** —
  offense, defense, sustain. The existing Balanced Alignment affinity stays
  alongside (design decision 1).
- **Single-item sets** carry no bonus — the item's effects are its power.
  Two demonstrate the pattern: Singularity (Chaos Orb) and Era 6 Relics
  (Era 6 Elixir).
- **A demo catalog**: 4 themed sets (Massive Rift, Deep Sea Connection,
  Petrificant Guard, Blightbound) plus the 2 single-item sets, 18 items
  total (the 8 roster items reassigned + 10 new). The schema — slot ×
  archetype × set × parameterized effects — is what later content phases
  scale toward hundreds.
- **The offer pool grows from 8 to 18 entries**; draws stay purely random
  (seed + wave), rarity weights unchanged.

## Out of Scope

- **The hundreds of items themselves** — content phases grow the catalog on
  this schema; the architecture is the deliverable here.
- **No dedicated super-rare tier.** Super-rare is expressed as Rare-tier
  weight on single-item sets for now; a dedicated tier is a content-phase
  dial (design decision 7).
- **No 2/4-piece set tiers** — one threshold per set in v1.
- **No affinity folding** — Balanced Alignment stays as-is until the catalog
  matures.
- **No set-targeted offers** — purely random is settled; bias can join later.
- **No catalog generator tooling** — definitions are hand-written Rust by
  design; a generator is possible later if the grind demands it.