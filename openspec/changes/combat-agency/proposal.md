## Why

`active-potion-use` shipped the first slice of the combat-agency layer Craig
sketched and built its seam on purpose: the autobattle config flag "is the seam
the deferred human-agency layer hangs from" (design decision 6). The flag now
gates the auto-drink policy, but the layer itself — the human acting during
battle — has never existed. Combat is still an opaque auto-resolve: the player
watches a finished trace.

Craig (2026-12-09), choosing Phase 2 and settling its shape in follow-up
answers: **round-stepping** (each round pauses before it resolves; the player
may act, then step) and **target selection** (the player picks which enemy the
player's strikes hit; frontmost-first remains the auto rule). **Retreating is
explicitly deferred** — it needs a flee-semantics decision (end the wave? end
the run?) that this change does not make. On review of the grounded change,
Craig added one requirement: **potions stay usable during autobattling** —
pause the battle, queue a potion, and it applies on the character's next turn
(design decision 4a).

## What Changes

- **A steppable combat seam**: the round loop is extracted into a single-round
  resolver; `resolve_battle` becomes a loop wrapper over it. Stepping a battle
  round by round produces the same trace as resolving it whole — the core stays
  deterministic, and the frontends gain a place to interleave player actions.
- **Target designation**: enemies gain a stable identity, and the player may
  designate one as the target of their next volley. The designation persists
  until the target falls; a dead or absent designation falls back to the
  frontmost-first auto rule (kill-carry unchanged). Item-triggered effects keep
  their own targeting.
- **Between-round potion use**: with agency on, the player may drink from the
  belt between rounds — healing (capped at max), purifying, or readying the
  potency buff for the rest of the battle. The auto-drink policy stays
  suppressed while autobattling is off (the flag already gates it).
- **Pause and queue during autobattling** *(Craig, on review)*: with the
  setting on, combat still auto-resolves — but the player may pause between
  rounds and queue a potion from the belt. The queued potion applies at the
  start of the character's next turn (just before the strike phase), and the
  auto-drink policy keeps running as the near-death backstop.
- **The autobattle flag becomes a real setting**: on means automatic rounds
  with pause-and-queue potion access; off means round-stepping with full agency
  (designation + immediate between-round drinking). Both frontends gain a way
  to flip it.
- **Spec deltas**: a new `combat-agency` capability (including the queue
  mechanic), and `round-based-combat` MODIFIED — the targeting requirement
  gains the designation override.

## Out of Scope

- **Retreating** — Craig deferred it: it needs a flee-semantics decision
  (end the wave with attrition kept and the reward forfeit? end the run?) that
  belongs to its own change.
- **Strike-stepping** — agency pauses between whole rounds, not between
  individual strikes; finer pacing is a vetoable upgrade.
- **Auto-*throwing* offensive consumables** — still no obvious autobattle
  policy (Craig's note from `active-potion-use`); deferred.
- **Making carried trigger items actively usable** — the pack-triggered "active
  use" pass remains parked; designation redirects the player's own volley only.