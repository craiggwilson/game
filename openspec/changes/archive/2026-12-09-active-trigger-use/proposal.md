## Why

Active trigger use is the last named item of the combat-agency layer Craig
sketched and the one the core already anticipates: `item_effects` is
equipped-only, and its own doc says *"triggering from the pack joins the
active-use inventory pass."* Trigger effects ship and see play — Venom Vial
and Era4Fang poison, Aegis of Embers rebuilds a shield — but only while
equipped, where they fire automatically every round (or whenever their
condition holds). A carried item's triggered effect is dormant: the pack is
safe storage, and its trigger never joins the fight.

Craig chose this as the next change (2026-12-09): make carried trigger items
actively usable, so a trigger item in the pack becomes a tactical reserve the
player can spend between rounds instead of a slot commitment that auto-fires.
The mechanics and the content already exist; this opens the seam.

## What Changes

- **Firing a carried trigger between rounds**: while the agency layer is
  active, the player may fire one carried item's triggered effect between
  rounds. It applies immediately with the effect's own targeting — a poison
  effect poisons the frontmost surviving enemy, a rebuild effect restores the
  player's targeted shield toward its maximum — consistent with the standing
  rule that triggered item effects keep their own targeting.
- **Equipped triggers are unchanged**: equipped items' triggered effects
  continue to resolve automatically each round. Active use is the pack's way
  into the fight, not a replacement for the equip auto-fire.
- **Carried-only, refused without a trigger**: only carried items that carry a
  triggered effect can be fired; firing a carried item with no triggered effect
  is refused, leaving the battle unchanged.
- **A new core seam**: `Battle` gains a pure seam beside `drink` / `designate`
  / `retreat` that fires a pack item's triggered effect. Resolution is
  unchanged, so determinism is preserved; the effect-application logic is
  shared with the round's item phase.
- **Spec delta**: `combat-agency` gains the active-trigger-use requirements
  (the agency layer is its home, alongside designation and potion use).

## Out of Scope

- **Autobattle active use** — firing rides the agency layer, so it is available
  while the agency layer is active (the setting off), like designation; while
  autobattling, carried triggers stay dormant. A pause-and-fire model for
  autobattle is a vetoable follow-up, mirroring pause-and-queue potions.
- **Player-chosen targeting** — a fired effect keeps its own targeting (poison
  hits the frontmost survivor; rebuild hits the player's shield). Redirecting
  item effects with designation stays out, per the standing rule.
- **Consuming or degrading the pack item** — firing applies the effect; the
  item stays in the pack (it is equipment, not a consumable, and the pack never
  degrades).
- **Auto-throwing offensive consumables** — still deferred (no offensive
  consumables exist yet).