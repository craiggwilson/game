# retreat — Design

Decisions recorded for Craig's veto. The flee semantics Craig deferred when
he parked retreating ("semantics can follow later") are decided here. Builds
on `combat-agency` — the between-round seam retreating hangs from.

## Decision 1 — Retreating ends the wave, not the run

Between rounds the player may withdraw from the fight: the battle ends as
**retreated**, attrition carries as-is (Health after the last resolved round),
essence earned so far is kept (it is granted on kill by the existing
round-based-combat rule — retracting it retroactively would contradict that
spec), the wave's reward choice is forfeit (offers are victory-gated, so the
reward-choice spec needs no change), the wave counter advances, and the run
continues to the next wave.

Why: the two naive readings are both broken. A **run-ending** retreat is
mechanically identical to losing the fight — shards bank at run end as a pure
function of depth reached and defeat is always available (just lose), so it
adds no decision, only flavor. An **unbounded wave-ending** retreat is a shard
farm: flee to any depth without fighting, then die once to bank the shards for
it (shards are depth-based and bank at run end). Ending the wave keeps
retreating a real lever — escape a fight you cannot win or will not survive —
while the once-per-run bound (Decision 2) closes the farm.

*Alternative considered:* a cost-based retreat (essence cost, damage, or a
scaling cost per flee) with no usage bound. Rejected for now — more moving
parts for the same containment; the once-per-run bound is the smallest thing
that works. *(Vetoable.)*

## Decision 2 — Once per run

The run tracks whether its retreat is spent; a second attempt is refused. This
is the exploit bound: one skipped wave can shift depth by a single wave (at
most crossing one shard threshold), where unbounded retreating decouples depth
from fighting entirely. The spent state lives with the run (frontend-side,
next to the other run state) — the core stays presentation-agnostic.

*Alternative considered:* no bound plus a shard rule change (count waves
cleared, not reached). Rejected — it rewrites shipped meta-progression
semantics for a problem the bound already solves. *(Vetoable.)*

## Decision 3 — A human decision in both settings, never automatic

Retreating rides the `combat-agency` seam: available between rounds in **both**
autobattle settings (the text example's between-round prompt, the prototype's
`StepWait`), because the pause exists in both settings already (that is what
pause-and-queue hangs from). No auto-retreat policy exists in either setting —
retreating is a decision about the run's future, and an autobattle policy for
it has no settled rationale (the same standing as auto-throwing offensive
consumables).

*Alternative considered:* agency-setting-only (retreat refused while
autobattling). Rejected — the seam is already there in both settings, and a
human watching an auto-resolve may want out exactly when the trace turns bad.
*(Vetoable.)*

## Decision 4 — The core seam: a retreat ending, never a resolved one

`BattleResult` gains a `Retreated` variant. The core exposes a pure retreat
seam — the battle ends as retreated, designation and queue are dropped, the
trace ends mid-fight — and `resolve_round`/`resolve_battle` never produce
`Retreated` on their own: only the explicit seam does. The frontend run loop
treats `Retreated` as "continue without a reward" instead of a run end
(today: any non-victory ends the run).

Why: the determinism guarantee is untouched (resolution is unchanged; retreat
is an external action, like designation and drinking), and the trace/replay
machinery needs no new shape — a retreated battle's trace is simply shorter.

*(Vetoable only in the sense of the variant's name and the seam's shape.)*

## Decision 5 — `--fast` never retreats

Scripted runs keep today's fight-to-the-end semantics regardless of any state:
the probe harness must not stall or diverge, and the committed arc (17 waves
cleared, fall at 18) stays byte-stable. Retreating is unreachable in
`--fast`, exactly as designation and between-round drinking are.

*(Not vetoable — it is the established probe contract.)*