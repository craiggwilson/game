# Tasks

Builds on `combat-agency` (the between-round seam active firing hangs from —
land that first). Small by design: the trigger model and its content already
exist; this opens the pack seam and wires it into the agency prompt.

## 1. Core: the fire seam (crates/game)

- [x] 1.1 Factor the triggered-effect application out of `item_effects` into a
  shared helper that applies one triggered effect (poison → frontmost survivor,
  rebuild → the player's targeted shield) to the battle state, so the round's
  item phase and the new seam can never diverge.
- [x] 1.2 `Battle::use_pack_item(index) -> bool` beside `drink` / `designate` /
  `retreat`: fires the triggered effect of the pack item at `index`, applies it
  now, and reports whether a triggered effect was there to fire (false for a
  missing index or an item with no triggered effect). Resolution never fires a
  pack trigger on its own (design decision 4).

## 2. Frontends

- [x] 2.1 Text example: a between-round command (a key that does not collide
  with the existing designate/drink/queue/retreat commands) fires the carried
  item at that index, in the agency setting; a non-triggered or missing carried
  item is refused with a message; the prompt line lists the fireable carried
  items; `--fast` never fires and the committed arc stays byte-stable.
- [x] 2.2 Prototype: fire a carried trigger during `StepWait` in the agency
  setting; the banner shows the fireable carried items (or that none are
  fireable); the refusal notice matches the text example. Keep the
  resolved-trace playback as the default shape.

## 3. Tests

- [x] 3.1 Core: firing a carried poison applies it to the frontmost survivor;
  firing a carried rebuild restores the targeted shield toward its maximum; a
  carried item with no triggered effect is refused (battle unchanged); an
  equipped trigger still auto-fires unchanged; resolution alone never fires a
  pack trigger.
- [x] 3.2 Example: the between-round fire command applies the carried effect;
  the existing committed arc stays green.
- [x] 3.3 The existing core + example tests stay green — list any legitimate
  adjustments (the shared-helper factoring touches `item_effects`).

## 4. Docs

- [x] 4.1 Update `openspec/brainstorming/game_design.md` (the agency layer now
  includes active trigger use — carried triggers are spendable reserves; the
  deferred remainder shrinks to auto-throwing and autobattle active use) to
  reflect the shipped layer.