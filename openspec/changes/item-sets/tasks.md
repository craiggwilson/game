# Tasks

## 1. Core: the set system and demo catalog (crates/game)

- [ ] 1.1 `SetId` enum (MassiveRift, DeepSea, Petrificant, Blightbound,
  Singularity, Era6Relics) + `Item.set` field — the call-site wave across
  core, examples, and prototype; catalog module (`catalog.rs`) with the
  `SetDefinition` table (name, threshold, bonus) per design decision 8, and
  bonus magnitudes as balance constants.
- [ ] 1.2 `set_bonuses(items) -> Vec<ActiveSetBonus>` fold (equipped only;
  threshold met → bonus; single-item sets never fire) + integration into the
  aggregation points: potency shapes fold at the combat potency point
  alongside the affinity, stability shapes into `net_stability_modifier`,
  resistance shapes into the resistance fold.
- [ ] 1.3 Demo catalog content per design decision 8's tables: 10 new items
  (Rift Edge, Lunar Signet, Riftwrath Focus, Tidebound Ring, Abyssal Charm,
  Petrified Plate, Granite Signet, Stonebound Charm, Blight Ring, Plaguecharm)
  and the 8 roster items' set assignments; offer pool grows 8 → 18 with the
  existing rarity weights.
- [ ] 1.4 Tests: threshold met/unmet; multiple sets active; single-item sets
  fire nothing; carried items excluded from completion; each bonus shape
  folds (potency, stability, resistance); every catalog item has a set and
  appears in the pool; existing 131 tests stay green (list legitimate
  adjustments).

## 2. Frontends: show the sets

- [ ] 2.1 The loadout line reports active set bonuses (text example; Bevy
  prototype wherever it reports affinity/loadout).
- [ ] 2.2 Run both frontends end to end and report the arc — the pool growth
  shifts offer composition again. Report, do not retune (design decision 10).

## 3. Docs

- [ ] 3.1 `brainstorming/game_design.md`: the Set Bonuses bullet — set system
  implemented (thresholds + Potency/Stability/Resistance bonuses; affinity
  coexists); note the content phases grow the catalog on this schema.