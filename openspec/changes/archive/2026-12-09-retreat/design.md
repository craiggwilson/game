# retreat — Design

Decisions recorded for Craig's veto. The flee semantics Craig deferred when
he parked retreating ("semantics can follow later") are decided here. Builds
on `combat-agency` — the between-round seam retreating hangs from.

## Decision 1 — Retreating ends the fight; the wave repeats

Between rounds the player may withdraw from the fight: the battle ends as
**retreated**, attrition carries as-is (Health after the last resolved round),
essence earned so far is kept (it is granted on kill by the existing
round-based-combat rule — retracting it retroactively would contradict that
spec), the wave's reward choice is forfeit (offers are victory-gated, so the
reward-choice spec needs no change), the wave counter does not advance, and the
run re-fights the same encounter — generation is deterministic from the index,
so the repeat is the same fight, entered with the attrition it carried out.

Why: Craig (2026-12-09): retreat "shouldn't mean 'skip the wave.' The wave
that was retreated from has to be repeated." A **run-ending** retreat was
already rejected — mechanically identical to losing the fight (shards bank at
run end as a pure function of depth reached, and death is always available, so
it adds no decision). The first grounding chose to advance the wave counter;
that reading lets a retreat skip a fight and still move the ladder, and Craig
rejected it. Repeating the wave keeps retreat a real escape lever — you leave
a fight you cannot win or will not survive, and you face it again carrying the
attrition it cost you. The bound (Decision 2) also keeps the repeat from
stalling: one retreat per run means at most one re-fight, after which the wave
must be won or lost.

*Alternative considered:* advancing the wave counter (the first grounding's
reading). Rejected by Craig 2026-12-09 — a retreat that skips the wave is not
a retreat from it. *(Settled by Craig.)*

## Decision 2 — Once per run (Craig, 2026-12-09)

The run tracks whether its retreat is spent; a second attempt is refused. The
spent state lives with the run (frontend-side, next to the other run state) —
the core stays presentation-agnostic.

Under Decision 1's repeat semantics the shard exploit is closed structurally —
a retreated wave does not advance depth, so retreating cannot farm
depth-based shards. Craig still chose to keep the bound for now, and it bounds
the acknowledged scouting loop: retreating makes the encounter visible, and
re-entering with fresh equipment is a real advantage; once per run keeps that
a one-time lever.

*Alternative considered:* unbounded retreat. Craig (2026-12-09): "let's leave
it as 1 per run for now" — the scouting use (enter, see the opposition,
retreat, equip, return) is acknowledged and deferred; revisit if unbounded
retreat is ever considered. *(Settled by Craig.)*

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

## Implementation addendum — judgment calls made while building

Calls the decisions above did not pin down, made during implementation and
recorded for veto.

### The seam's exact shape

The core seam is `Battle::retreat(&mut self)`, a method beside `designate` /
`drink` / `queue_potion`: it drops the designation and the queued potion, sets
a new `Battle::ended` flag, and leaves the trace untouched. `ended` is the
only state the seam adds, and resolution does not read it: under Decision 4
the resolution functions cannot return `Retreated`, so a guard there would
have to report a resolved ending (Stalemate at worst) for a retreated battle —
a lie. Decision 4's own words carry the other half: resolution is unchanged.
The flag is the contract instead — "no further rounds resolve" is enforced by
the steppers reading `ended` and stopping (both frontends do; `--fast` never
retreats, so it never meets an ended battle). `RoundOutcome` gains no variant
(the retreat ending is not a round outcome), and `BattleResult::Retreated` is
reachable only through the seam.

### The manage phase after retreat

The text example runs the between-waves manage step after a retreated wave
like any continued wave; under the repeat semantics that step sits between
the retreat and the re-fight — exactly the scouting loop (retreat, re-equip
for the encounter, return). The prototype skips it, because there the manage
phase hangs off the reward pick and a retreated wave forfeits the reward.
Each frontend keeps its existing structure rather than inventing a shared
rule.

### Re-fighting the retreated wave

The repeat needs no new state: both frontends regenerate the encounter from
the unchanged wave index, and generation is a pure function of the index (the
core's determinism guarantee), so the repeat is the same formation with the
carried run state. The one thing to get right is the essence baseline — each
frontend re-measures essence gained against the post-retreat signature (the
prototype's `pre_signature`, the text example's per-fight `before`), so
essence earned before the retreat is kept exactly once and the re-fight's
kills count anew on top. The cleared score stays coherent for free: the text
example's `index - 1` and the prototype's `wave_index - 1` count only waves
won, so a retreated wave enters the score only if the repeat is won — and
then once, at its own index.

### Score semantics

Under Decision 1's repeat semantics a retreated wave does not advance depth:
the score is depth reached and the wave the run fell on counts, so retreating
and then falling on the same wave counts that wave once. The first grounding's
advance-the-wave reading is superseded (Craig, 2026-12-09); no score
bookkeeping was added.

### Keybinding placement and prompt wording

The text example takes `r` at the between-round prompt in both settings, with
the prompt lines extended `· [r] retreat` and the refusal reading "the retreat
is spent — this run has no retreat left". The prototype takes `R` during
`StepWait` in both settings; the banner gains a persistent retreat state line
("retreat: available" / "retreat: spent for this run") and the keybinding
lines gain `R retreat`, with the same refusal notice as the banner's action
line.