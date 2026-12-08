## Why

The roadmap's inventory system — "slots, weight limits" — shipped its weight
half only. Craig defined the slot model on 2026-12-07: **body-part slots —
helmet, body, boots, right hand, left hand, two rings, one necklace** — plus
a **backpack** for carried items (a follow-up change, his vision recorded in
`brainstorming/game_design.md`). This replaces the per-archetype limits
(physical 3 / magic 3 / artifact 1) an earlier grounding of this change had
proposed before Craig's list arrived. Slots are what turn a loadout from "ten
light items" into a build, and the item-set architecture sits on top of this
model: slot is the item's second identity axis beside archetype.

## What Changes

- **A `Slot` enum in the core**: Helmet, Body, Boots, RightHand, LeftHand,
  Ring, Necklace. Every item carries exactly one slot (carried, slotless
  items arrive with the backpack change).
- **Per-slot capacities as balance constants**: Ring holds two items, every
  other slot holds one — nine equipped slots in total.
- **`equip_rejection` becomes the single source of truth** for equip
  eligibility — `SlotFull(slot)` vs `Overweight`; `can_equip` wraps it. The
  weight-capacity rule is unchanged and still applies alongside slots.
- **The seven-item roster gains slot assignments** (provisional POC mappings,
  design decision 2).
- **Both frontends** apply the check and report the reason: which slot is
  full vs too heavy.

## Out of Scope

- **The backpack** — carry capacity, spare equipment, potions, passive
  carry-auras, expandable magic backpacks. The next change (`backpack`),
  grounded after this ships. Craig's vision is recorded verbatim in
  `brainstorming/game_design.md` so nothing is lost.
- **No slot types beyond Craig's list** (no belt, quiver, or cape). Noted for
  the catalog design: vials and elixirs may want a belt someday.
- **No seed retuning.** Slots bind differently than weight, so the tuned
  seed-0x55 arc shifts; the new trajectory is reported, not retuned.
- **No item-set/affix architecture** — grounded separately after slots.