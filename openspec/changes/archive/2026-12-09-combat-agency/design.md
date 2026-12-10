# combat-agency — Design

Decisions recorded for Craig's veto. Builds on `active-potion-use` (its
autobattle flag is the seam this change hangs from). Craig settled the shape on
2026-12-09: round-stepping + target selection; retreating deferred.

## Decision 1 — Round-stepping: a single-round resolver the frontends drive

`resolve_battle`'s body is extracted into `resolve_round` — one round, the same
internal order (poison ticks, item effects, the player's strike, the auto-drink,
the enemy phase, the lifecycle tick, the snapshot) — and `resolve_battle`
becomes a loop wrapper over it, capped by `MAX_BATTLE_ROUNDS` exactly as today.
The single-round resolver reports how the round ended (ongoing / victory /
defeat / stalemate) so a stepper knows when to stop.

Why: the smallest seam that gives the frontends a place to act. Stepping a
battle round by round must produce the same trace as resolving it whole — the
determinism guarantee is unchanged, and a test asserts the equivalence.

*Alternative considered:* strike-stepping (pausing between individual strikes).
Rejected for this phase — it interrupts the round loop mid-volley, which the
trace, the replay, and the prototype's animation are not shaped for. Craig
chose round-stepping. *(Vetoable.)*

## Decision 2 — Target designation: a stable enemy id, a persisting intent

`Enemy` gains a stable `id` (assigned from the entry's position at battle
construction) because `collect_the_fallen` partitions the formation and shifts
positions — a positional designation would silently re-target after a kill. The
battle carries a `designated_target: Option<usize>` (an enemy id), set between
rounds by the player.

The designation redirects the player's volley while its enemy stands: every
attack in the round hits the designated enemy, and — exactly as the frontmost
rule does today — a kill carries the rest of the volley onto the next
frontmost survivor. When the designated enemy falls (or the designation is
cleared), targeting falls back to frontmost-first. Item-triggered effects keep
their own targeting rules; the designation redirects the player's own strikes
only.

Why: focus fire is the smallest real agency — one field, one branch in the
volley, no new combat math. Persisting the designation (rather than a
one-shot-per-round intent) means the player designates once and the volley
focuses until the target drops; re-designating is always available.

*Alternative considered:* designation by enemy name. Rejected — names are not
unique in a formation. *(Vetoable, especially the persist-vs-one-shot choice.)*

## Decision 3 — Between-round potion use reuses the potion rules

With agency on, the player may drink from the belt between rounds: healing
(capped at the battle's max Health), purifying (the existing `rules::purify`
transition), or the potency buff (rest of this battle — the buff field the
between-wave use already sets is read by the same additive path, so a
mid-battle drink simply applies from that round on). The belt lives on the
battle's player for the fight (the `active-potion-use` carry), and the fight's
ending belt carries back with the rest of the run state.

The auto-drink policy stays suppressed while autobattling is off — the flag
already gates it (`active-potion-use` decision 5/6), so agency-on means the
human drinks, not the policy.

*Why not a new "throw" system:* offensive consumables have no settled policy
(Craig's note); healing/purifying/buff are the proven effects. *(Vetoable.)*

## Decision 4 — The autobattle flag gates stepping agency; potions ride both modes

The setting is the existing per-run flag, now with two faces: **on** — combat
resolves automatically, the auto-drink policy runs, and the player may **pause
between rounds and queue a potion** (Decision 4a); designations are ignored.
**Off** — rounds step, and between rounds the player may designate a target and
drink a potion immediately (Decision 3). Both frontends gain a way to flip the
setting (the text example in its sanctum/menu flow, the prototype in its manage
phase); the flag defaults to on, as shipped.

The text example's `--fast` scripted mode keeps auto-resolve semantics
regardless of the flag: the probe harness must not stall on agency prompts, and
the committed arc stays reproducible.

*Alternative considered:* a separate "agency" flag. Rejected — the two settings
are two faces of one question (who acts in battle), and one flag keeps the seam
single. *(Vetoable.)*

## Decision 4a — Pause and queue: potions during autobattling *(Craig, on review)*

Craig, reviewing this change: *"during auto-battling, the user should still be
able to use/toss potions. I think this can be done by pausing the battle and
using/tossing a potion. This would get applied on the next time the characters
turn comes up."*

The mechanic: the battle pauses between rounds; the player queues one potion
from the belt; the queued potion is consumed and **resolves at the start of the
character's next turn** — inserted into the round order just before the player's
strike phase, so a ready potency buff colors that turn's volley, a heal lands
before the attack, and a purification cleanses before the round's state tick.
One queue slot: queuing while one is already queued is refused (the potion stays
on the belt); in practice the slot is always empty at a pause, since the
following round resolves it.

The auto-drink policy keeps running in this mode as the near-death backstop: a
queued heal that lifts Health above the threshold naturally suppresses it, and
if Health is still below it, the policy fires later in the same round — no
special-casing.

"Use/toss" is read as **consuming a belt potion** — the game has no offensive
consumables yet, and auto-*throwing* remains deferred (Out of Scope).

*Alternative considered:* applying the queued potion immediately during the
pause. Rejected — Craig's model is an action on the character's turn, and the
queued timing is what makes the buff reliably color the next volley. The
difference is observable only around poison ticks (the queued heal lands after
them). *(Vetoable.)*

## Decision 5 — Retreating is deferred, not approximated

Craig chose target selection first; retreating needs a flee-semantics decision
(end the wave with attrition kept and the reward forfeit? end the run? a cost?)
that this change does not make. No retreat-shaped code lands here — the seam
(round-stepping + between-round actions) is exactly what a later retreat would
hang from. *(Vetoable only by adding it to this change.)*

## Sequencing note

Core first (the seam and the designation), then the text example's agency loop,
then the prototype's stepped playback. The prototype's stepped playback is the
heaviest piece and the natural candidate to cut to a minimum if the change
balloons — report rather than cut silently.

## Implementation addendum — judgment calls made while building (vetoable)

Recorded 2026-12-09 against the shipped code; none of these revisits Decisions
1–5, they are the open questions the decisions left to the implementation.

1. **The prototype resolves rounds incrementally in *both* settings.** With
   autobattling on, the battle used to resolve whole before its trace replayed —
   a queued potion could not affect an already-resolved trace, so Decision 4a's
   pause-and-queue is only realizable if the next round resolves *after* the
   pause. "Resolved-trace playback stays the default shape" (task 2.3) is read
   as the presentation shape: each round still resolves before it is revealed,
   and with no pause taken the trace is byte-identical to the old whole-resolve
   (the stepping-equivalence test proves it). The only observable difference is
   the pause menu itself.
2. **The prototype's pause key is `Space`, and during a battle it arms the
   between-rounds belt pause instead of freezing the clock.** Decision 4a says
   "the battle pauses between rounds" — the boundary pause *is* the pause.
   Outside a battle `Space` still freezes the clock as before; the mid-round
   freeze is gone (the speed keys remain).
3. **The prototype keeps a display-only copy of the designation** (the enemy
   id, which is its view's position). The core clears the designation the moment
   its enemy falls — mid-round, when a kill lands — but the round's strikes are
   revealed *after* the round resolves, so the display copy persists until the
   enemy's view dies. That is what makes the revealed volley show the same
   kill-carry onto the next survivor the core computed, instead of losing the
   designation before the round is shown.
4. **Between-round drinking in the prototype derives the restored amount from
   the Health delta** rather than a new core return type (`Battle::drink` stays
   a boolean), and the notice is generic for the non-heal effects.
5. **The text example steps in *both* settings** (task 2.2's wording): with the
   setting on, interactive battles still prompt between rounds — a number
   queues, Enter/EOF continues — because the queue is only realizable if the
   next round resolves after the prompt. `--fast` keeps today's whole-resolve
   and trace replay untouched; the committed arc stays byte-stable (verified:
   17 waves cleared, fall at 18).
6. **The prototype's banner numbers the standing formation** (positions shift
   as enemies fall, so a digit maps to the current formation, resolved to the
   enemy's stable id), while the scene's foe cards keep their starting
   positions and grey out when fallen — a pre-existing display quirk, unchanged.
7. **`RoundOutcome` converts to `BattleResult` via `From`** in the core, so both
   frontends map a finished round's outcome without duplicating the match;
   `Ongoing` maps to `Stalemate` only as the loop wrapper's cap-bound end.
8. **Queued drinks are revealed at the round's start** in the prototype's
   replay, the same display approximation the auto-drink already uses (the bar
   tracks the end-of-round snapshot).
9. **The prototype ships without tests** (it had none before this change — a
   Bevy window app); the stepping guarantee it relies on is the core's
   equivalence test, and the prototype's step wiring is glue over that seam.