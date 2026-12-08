# Tasks

## 1. Core: the swap operations (crates/game)

- [x] 1.1 `unequip_to_pack`: move an equipped item to the backpack when
  `can_pack` allows; reject when the pack is full. Preserve condition and
  effects. Pure function over the two item slices (house pattern), with the
  rejection reason surfaced for frontend display.
- [x] 1.2 `equip_from_pack`: move a carried item to the loadout when
  `equip_rejection` returns `None`; reject otherwise (reuse the existing
  reasons — SlotFull, Overweight, NoSlot). Preserve condition and effects.
- [x] 1.3 Tests: pack accepts an unequipped item; full pack rejects; equip
  check accepts a carried item; failed equip check rejects (slot full,
  overweight); moved items keep condition and effects; breaking a completed
  set drops its bonus (the sharp live-recompute case); the existing 141 tests
  stay green (list any legitimate adjustments).

## 2. Frontends: the manage phase

- [x] 2.1 Bevy prototype: a manage phase (out of combat) with player-driven
  swapping between equipment and pack, rejection reasons shown (slot full,
  pack full, overweight). Keybindings are the prototype's choice, documented
  in code.
- [x] 2.2 Text example stays fully automatic — no manage phase (design
  decision 3); confirm its arc is unchanged.

## 3. Docs

- [x] 3.1 `brainstorming/game_design.md`: the Backpack bullet — swapping
  implemented (equip/unequip between pack and loadout); active potion use
  noted as its own follow-up change. Flip the relevant Phase 3 checkbox if
  present.