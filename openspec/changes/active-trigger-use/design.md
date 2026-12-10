# active-trigger-use — Design

Decisions recorded for Craig's veto. Completes the combat-agency layer: the
core's `item_effects` doc already anticipates this ("triggering from the pack
joins the active-use inventory pass"). Builds on `combat-agency` — the
between-round seam active firing hangs from.

## Decision 1 — Firing a carried trigger is a between-round agency action

While the agency layer is active, the player may fire one carried (pack) item's
triggered effect between rounds. It applies **immediately**, with the effect's
**own targeting**: a poison-application effect poisons the frontmost surviving
enemy, a shield-rebuild effect restores the player's targeted shield toward its
maximum. Equipped items' triggered effects keep resolving automatically each
round, unchanged.

Why: the pack is currently safe storage — a carried item's triggered effect is
dormant. Making it fireable on demand turns a trigger item carried in the pack
into a **tactical reserve**: the player spends a round's action to land poison
or rebuild a shield at a moment of their choosing, instead of committing an
equip slot to an effect that auto-fires whenever its condition holds. That is
the tactical lever the agency layer has been missing. Applying immediately
matches `drink` (the other between-round effect application), and keeping the
effect's own targeting honors the standing rule that triggered item effects
keep their own targeting (designation redirects only the player's volley).

*Alternative considered:* player-chosen targeting for fired effects (pick which
enemy to poison). Rejected for now — it would extend targeting beyond the
volley and complicate the seam; the frontmost-survivor rule is the effect's own
and is enough. *(Vetoable.)*

## Decision 2 — The bound falls out of the one-action-per-round prompt

At most one active trigger use per round. This is not new tracking: the
between-round prompt already gives the player exactly one agency action per
round (designate, drink, queue, retreat, or continue), so firing a carried
trigger is just another option in that slot — it competes with designating and
drinking for the round's action. The trade-off is real by construction.

Why: the existing `fight_interactive` loop prompts once before each
`resolve_round`, and `act_between_rounds` handles one command per prompt.
Firing fits that structure with no new state and no new bound to enforce.

*(Not vetoable — it is the established agency-prompt structure.)*

## Decision 3 — Available only while the agency layer is active

Firing is offered only while the agency layer is active (the autobattle
setting off), like designation; while autobattling, carried triggers stay
dormant.

Why: the combat-agency spec gates the stepping agency layer on the setting —
on means automatic resolution with designations ignored. A per-round tactical
action belongs to the gated layer, so it follows the same gate. This keeps
autobattling the hands-off mode and keeps the change smallest (no pause-and-fire
model).

*Alternative considered:* available in both settings via the pause, mirroring
retreat and pause-and-queue potions. Rejected for now — it needs a fire-during-pause
path and makes autobattle less hands-off. A natural vetoable follow-up if Craig
wants reserves spendable while autobattling. *(Vetoable.)*

## Decision 4 — The core seam: fire a pack item's triggered effect

`Battle` gains a pure seam beside `drink` / `designate` / `retreat` —
`use_pack_item(index) -> bool`: it fires the triggered effect of the pack item
at `index`, applies it to the battle state now, and reports whether a triggered
effect was there to fire (false for a missing index or an item with no triggered
effect). The effect-application logic is shared with the round's item phase so
the two can never diverge. Resolution (`resolve_round` / `resolve_battle`) is
unchanged and never fires a pack trigger on its own; active use is an external
action like designation and drinking, so determinism is preserved.

Why: it matches the existing seam shape (return a bool for "did it act"), keeps
the core presentation-agnostic, and the shared application logic means a fired
pack effect behaves exactly like the same effect firing from the equip phase.

*(Vetoable only in the seam's name and signature.)*

## Decision 5 — `--fast` never fires a pack trigger

Scripted runs keep today's fight-to-the-end semantics: the probe harness must
not stall or diverge, and the committed arc (17 waves cleared, fall at 18) stays
byte-stable. Firing is unreachable in `--fast`, exactly as designation and
between-round drinking are.

*(Not vetoable — it is the established probe contract.)*