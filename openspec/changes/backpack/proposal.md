## Why

Craig's inventory vision (2026-12-07): *"there should be a backpack that can
carry some number of things... there can also be items that don't get
equipped in a slot, but are just there to be carried around. These would be
potions, for instance, but could also be magical items that imbue some
benefit just by having them in the pack."* The slots change shipped nine
positions and nothing-unequips: every pick that fails an equip check is lost,
and slotless items (potions, charms) cannot exist at all. The backpack
completes the inventory story — overflow becomes carry, carry becomes aura —
and is the prerequisite for the swap/active-use inventory pass that follows.

## What Changes

- **`Item.slot` becomes `Option<Slot>`**: `Some` = equipped, `None` = carried.
  One item type; no parallel carried-item type.
- **A `Backpack` alongside `Equipment`** — core component and both frontends'
  run state — with a count-based capacity, `BACKPACK_CAPACITY` (start 4).
  Weight stays the equipment constraint; the pack carries by count.
- **Carry auras**: a carried item folds its explicit effects into the same
  aggregation points as equipped items' effects, but contributes no equipped
  loadout identity — no archetype stability profile, no pressure, no weight,
  no affinity membership.
- **Reward routing**: equipment → pack → left behind. A pick that fails the
  equip check is packed when the pack has room; a slotless item always
  routes to the pack.
- **One carry item in the offer pool**: Deep Sea Charm (Uncommon, slotless,
  magic, +6 stability aura) — the pool needs a carry item or the pack never
  appears in the arc.
- `EquipRejection::NoSlot` keeps the equip fold total: a slotless candidate
  is rejected as not-equipable rather than falling through.

## Out of Scope

- **Swapping / unequipping** (pack ↔ equipment). "Extra helmets" as active
  swaps need frontend actions; they join the next inventory pass. This change
  gets picks into the pack, not items out of slots.
- **Active potion use.** A combat mechanic — it joins the active-abilities
  pass. Passive carry-potions are expressible today as slotless items.
- **Expandable magic backpacks.** Craig's "perhaps... could" — capacity is a
  balance constant until a backpack-item story exists.
- **Pack degradation.** Pack items keep full condition (safe storage) this
  pass; design decision 4 records the reversal.
- **No catalog/set/affix work** — untouched.