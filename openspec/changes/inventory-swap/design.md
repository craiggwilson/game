## Context

Inventory today is one-way: rewards route equipment → pack → left behind
(`backpack`), and nothing ever moves back. The `equippable-slots` fold
(`equip_rejection`: slot positions + weight) and the backpack fold
(`can_pack`: count capacity) are the two checks any movement must respect;
the loadout's every consequence — set completion, affinity, net stability,
corruption margins — is a pure fold over the equipped slice, so a moved item
recomputes everything for free.

The demo arc made the gap concrete: the auto-pick takes Iron Sword
(two-handed) at wave 2, both hand slots lock for the rest of the run, and no
hand/ring set member can ever be equipped again — the arc completes exactly
one set (Petrificant Guard) across 33 waves.

## Decisions

Judgment calls made while working unsupervised, with how to reverse each.

1. **Swap = two composed operations, not a new mechanic.** `unequip_to_pack`
   moves an equipped item when `can_pack` allows; `equip_from_pack` moves a
   carried item when `equip_rejection` returns `None` (slot positions,
   weight, and `NoSlot` for slotless). Why: the checks are already the single
   source of truth; a "swap" primitive would re-state them. Reversal: a
   single swap op if composition proves awkward at a call site.
2. **The model places no timing restriction; frontends gate.** The operations
   are valid any time between fights at minimum; whether management is
   offered mid-combat is a frontend decision (the prototype gates it to a
   manage phase, out of combat). Why: keeping the core timing-free avoids
   encoding one UI's rules into the model. Risk noted: a future frontend
   could allow mid-combat swaps — that is its choice to make visibly.
3. **The text example stays fully automatic.** It is the deterministic oracle
   for the combat/reward loop (fixed seed, auto-pick); management is a player
   action, and faking player input would undermine both. Consequence: the
   text arc stays single-set by design — the prototype is where a human builds
   a multi-set loadout. Reversal: a smarter demo-bot policy (e.g. set-aware
   picking) if Craig wants the text arc to show sets; that is a picking-policy
   change, not an inventory one.
4. **Active potion use is deferred to its own change.** Usable-item semantics,
   combat integration, and UI make it a combat mechanic rather than an
   inventory mutation; the ordering question's "rides along" framing was
   loose and this proposal walks it back explicitly. Slotless items already
   express passive carry-potions today. Reversal: fold it in if Craig wants
   it here anyway.
5. **Moved items keep condition and effects.** A swap moves the same item;
   nothing degrades or resets in transit (consistent with the pack's safe-
   storage rule). Reversal: condition loss on movement if the fiction ever
   wants wear-and-tear.
6. **Folds recompute live — no bookkeeping.** Set completion, affinity, net
   stability, and corruption margins are folds over the equipped slice; after
   a move they simply read the new arrangement. A test proves the sharpest
   case: unequipping drops a completed set below threshold, and its bonus
   stops applying.

## Risks

- **The prototype's manage phase is human-driven.** Verification there is
  compile + launch + keybinding documentation; a real playthrough is Craig's.
- **The text arc is unchanged** (still 33 waves, still one set) — this change
  adds player agency, not demo variety. The balance pass remains the lever
  for how the arc reads.
- **Swap-enabled builds get stronger** (degraded gear can be replaced), which
  may lengthen runs further once a human plays well; balance follows.