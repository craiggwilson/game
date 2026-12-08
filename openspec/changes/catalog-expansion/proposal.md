## Why

Craig's north star (2026-12-07): **hundreds-to-thousands of items, every item
in a set, sets targeting varying playstyles/builds with unique bonuses, some
sets single-item super-rare powerhouses.** The `item-sets` change built the
architecture — the set schema, the set-bonus fold, the catalog module — with an
18-item demo catalog. This is the first real content phase: growing that catalog
on the schema, the first batch toward the hundreds. The settled format decisions
(`brainstorming/rewards.md` §7) hold: **Rust definitions** (typed consts, no data
loader) and **purely random offers** (seed + wave, no set-bias).

## What Changes

- **Six new sets** on the existing schema — five multi-item (threshold 2, each
  granting a set bonus) and one single-item super-rare powerhouse (no bonus).
  A playstyle taxonomy grounded in the game's existing lore, filling the gaps
  the demo catalog left:
  - **Cinderfall Pact** — pure-solar burst offense.
  - **Moonveil Wards** — lunar resistance (a defense type no set covered).
  - **Stillwater Vigil** — corruption sustain (stability + a second purify).
  - **Venomsoak Regalia** — a stronger poison lineage than Blightbound.
  - **Emberguard Aegis** — solar resistance + the first shield-rebuild items,
    finally giving `RebuildShield` a use.
  - **Riftheart** — a single-item super-rare Artifact, the second powerhouse
    alongside Singularity.
- **~24 new items**, the 8 roster + 18 demo members untouched. The batch fills
  the two empty slots (helmet, boots), adds carry auras with passive effects,
  and spreads rarities across the pool.
- **The offer pool grows 18 → 42.** Draws stay purely random, so the seed-0x55
  arc shifts again (report, do not retune).

## Out of Scope

- **The hundreds of items themselves** — later content batches grow the catalog
  on this schema; this is the first batch and the taxonomy it establishes.
- **No new set-bonus shapes or effect kinds.** The batch stays entirely on the
  existing schema (Potency/Stability/Resistance bonuses; the seven `EffectKind`s).
  New shapes/kinds are architecture changes, not content.
- **No set-targeted offers.** Purely random is settled; bias can join later.
- **No active potion use** — its own change (carried triggered effects stay
  inert until then).
- **No balance retune** — the standing discipline; magnitudes are demo tuning.