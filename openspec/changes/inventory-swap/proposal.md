## Why

The backpack change shipped carry space and auras, but items can still only
move one way: into the loadout or the pack, never between. Craig's
"extra helmets" vision needs the return path — swapping a degraded or
outclassed piece for a spare — and the demo arc exposed the gap concretely:
Iron Sword's two-handed mark locks both hand slots from wave 2 and nothing
can displace it, so no hand/ring set ever completes after that. Swapping
completes the inventory story: the loadout becomes something the player
*manages*, not something that accumulates.

## What Changes

- **Two inventory operations in the core**: `unequip_to_pack` (an equipped
  item moves to the backpack when there's room) and `equip_from_pack` (a
  carried item joins the loadout when it passes the existing equip check).
  Both compose the single source of truth — `equip_rejection` and
  `can_pack` — with no new rules. Moving preserves condition and effects.
- **Live recomputation**: every fold — set completion, affinity, stability,
  corruption margins — follows the new arrangement automatically; unequipping
  a completed set's last member breaks the set and its bonus.
- **A manage phase in the Bevy prototype**: player-driven swapping between
  equipment and pack, with rejection reasons shown (slot full, pack full,
  overweight). Keybindings are the prototype's choice, documented in code.
- **The text example stays fully automatic** — it is the deterministic oracle
  for the combat/reward loop, and management is a player action. Its arc is
  unchanged by this change.

## Out of Scope

- **Active potion use.** Bigger than it looks: usable-item semantics, combat
  integration, and UI make it a combat mechanic, not an inventory one — it
  gets its own change. (The "rides along" framing in the ordering question
  was loose; this proposal walks it back explicitly.)
- **No swap timing restrictions in the model.** The operations are valid any
  time; frontends gate when management is offered. Mid-combat exploitability
  is a frontend-gating question, noted in design.
- **No smarter demo-bot policy.** The text auto-pick does not learn to swap;
  the text arc stays single-set by design (design decision 3).
- **No balance retune** — the standing discipline; the 33-wave arc reads as
  it does until Craig asks for a pass.