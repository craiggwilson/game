# Tasks

## 1. Core: the backpack (crates/game)

- [x] 1.1 `Item.slot` becomes `Option<Slot>` (Some = equipped, None =
  carried); `EquipRejection::NoSlot` for slotless candidates so the equip
  fold stays total; mechanical call-site updates across core, examples, and
  prototype.
- [x] 1.2 `BACKPACK_CAPACITY` balance constant (4, documented: count-based,
  Craig's "some number of things"); pack capacity accessor.
- [x] 1.3 `Backpack { items: Vec<Item> }` component alongside `Equipment`,
  same thin-wrapper-over-pure-folds pattern; carry-aura folds: a pack item's
  explicit effects contribute to the same aggregation points as equipped
  items' effects (potency, granted attacks, resistance, stability effects,
  purify), while pack items contribute no archetype profile, no pressure, no
  weight, no affinity membership. Pack items do not degrade (design decision
  4).
- [x] 1.4 Deep Sea Charm in the offer pool: Uncommon, slotless, magic
  archetype, `EffectKind::Stability(6)` aura (design decision 6).
- [x] 1.5 Tests: pack capacity accept/reject; aura fold (a carried stability
  item shifts effective stability and the corruption comparison);
  `NoSlot` rejection; slotless items never equip; pack items excluded from
  weight/pressure/affinity folds. The existing 120 tests stay green (list any
  legitimate adjustments).

## 2. Frontends: route picks through the pack

- [x] 2.1 Run state gains `pack`; `apply_choice` routes equipment → pack →
  left behind; messages: "squired in pack (n/4)" and "pack full (4/4)"; the
  loadout line reports equipped and packed.
- [x] 2.2 Auto-pick prefers equipment-fit, then pack-fit (innates always
  fit).
- [x] 2.3 Bevy prototype: same routing and messages via run.rs.
- [x] 2.4 Run both frontends end to end and report the arc — the charm
  changes offer-pool composition, so the seed-0x55 trajectory shifts again.
  Report, do not retune.

## 3. Docs

- [x] 3.1 `brainstorming/game_design.md`: the backpack bullet — implemented,
  with swapping and active potion use noted as the follow-up inventory pass;
  flip the Phase 3 inventory checkbox accordingly.