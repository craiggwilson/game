# Tasks

## 1. Core: the new sets and catalog (crates/game)

- [ ] 1.1 Six new `SetId` variants (CinderfallPact, MoonveilWards,
  StillwaterVigil, VenomsoakRegalia, EmberguardAegis, Riftheart) + their
  `catalog::definition` arms + `ALL_SETS` grown to 12. Set-bonus magnitudes as
  new balance constants (Cinderfall/Venomsoak potency, Moonveil/Emberguard
  resistance, Stillwater stability), documented per design decision 6.
- [ ] 1.2 The 24 new items per design decision 8's tables, built with the
  existing `forged` helper (archetype, effects, energy, slot, set). Carry items
  get passive effects only (design decision 3); poison/shield items go in
  equipped slots. Helmet and boots slots get their first catalog items.
- [ ] 1.3 Offer pool grows 18 → 42 with the existing rarity weights (Common 6 /
  Uncommon 3 / Rare 1 per entry); the new Rare-tier Riftheart joins the
  milestone pool. No change to the draw mechanics.

## 2. Tests

- [ ] 2.1 Every new set completes at its threshold and grants its bonus; the
  single-item Riftheart set never fires. Each new bonus shape folds (potency,
  resistance-Lunar, resistance-Solar, stability). The existing 148 tests stay
  green (list any legitimate adjustments — `every_set_has_a_definition` and
  `the_pool_holds_the_full_catalog` assert counts/membership and will change).
- [ ] 2.2 Every new item has a set, appears in the pool, and — for carry items —
  folds its passive aura while packed; carried triggered effects would not fire
  (none are added). Catalog-coverage test grows to the full 42.

## 3. Frontends

- [ ] 3.1 The loadout line already reports active sets generically — confirm
  the new sets render; no frontend logic change expected. Run both frontends
  end to end and report the arc — pool growth shifts offer composition. Report,
  do not retune (design decision 7).

## 4. Docs

- [ ] 4.1 `brainstorming/game_design.md`: the Set Bonuses bullet — the content
  phase's first batch landed (playstyle taxonomy, 6 new sets, ~24 items); note
  later batches grow the catalog on this schema. Flip the Phase 3 loot checkbox
  if this closes it.