# Tasks

## 1. Core: body-part slots (crates/game)

- [ ] 1.1 `Slot` enum in components — Helmet, Body, Boots, RightHand,
  LeftHand, Ring, Necklace — with a display name for frontend messages;
  `Item` gains a `slot` field (alphabetical field order; `Item::new` and the
  `forged` helper updated; all call sites and test fixtures mechanically
  updated).
- [ ] 1.2 Balance constants: per-slot capacities — Ring 2, every other slot 1
  — plus a `slot_capacity(slot)` accessor, documented with the why (Craig's
  slot list; rings pair).
- [ ] 1.3 `itemization::equip_rejection(items, candidate, base_stability) ->
  Option<EquipRejection>` — `SlotFull(Slot)` | `Overweight`, one source of
  truth; `can_equip` becomes a wrapper. Slot positions derive from the
  equipped items (design decision 3).
- [ ] 1.4 Roster slot assignments per design decision 2's table (Iron Sword
  and Chaos Orb right hand; Arcane Focus and Venom Vial left hand; Wardstone
  necklace; Lodestone body; Era 6 Elixir ring).
- [ ] 1.5 Tests: full slot rejects with weight room; ring holds two, third
  rejected; per-slot independence; `can_equip` agrees with `equip_rejection`.
  The existing 111 tests stay green (fix only what the `Item` shape
  legitimately breaks, and list them).

## 2. Frontends: slots in the pick path

- [ ] 2.1 Text example: auto-pick considers slots as well as weight;
  `apply_choice` reports the reason — "ring slots full (2/2)" vs "too heavy
  (x/y)"; the equipped line names the slot.
- [ ] 2.2 Bevy prototype: same check and reason in its reward phase.
- [ ] 2.3 Run both frontends end to end and report the new arc trajectory
  (waves cleared; corruption, Elixir, Uniqueness save, Stillheart, first
  left-behind pick, defeat beats). Slots shift the tuned seed-0x55 arc —
  report, do not retune (design decision 5).

## 3. Grounding and docs

- [x] 3.1 Broaden the unarchived `reward-choice` delta's "chosen item"
  scenario from weight-capacity to the equip check (done in the grounding
  commit).
- [ ] 3.2 Update `brainstorming/game_design.md`: inventory-system checkbox —
  body-part slots now implemented; backpack noted as the next change.