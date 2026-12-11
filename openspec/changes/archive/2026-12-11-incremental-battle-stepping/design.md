# Design

## Context

See proposal.md — Why. Current-state facts that shape the approach:

- `resolve_round` runs a fixed phase script — `poison_ticks`, `item_effects`,
  `apply_queued_potion`, `player_strikes` (the volley), `auto_drink`,
  `enemies_strike`, `tick_state`, `snapshot` — and pushes one `RoundLog` onto
  `battle.trace`. `resolve_battle` is already a loop over `resolve_round`. Both
  are free functions, called from `gameplay.rs` (3 sites), `sim.rs` (2),
  `playback.rs` (2), and ~60 battle tests.
- Exchanges are already enumerated *inside* the trace: `RoundLog.strikes` is
  "every exchange that happened, in resolution order." `ItemTrigger` already
  names its target — but `Strike` carries `damage` / `damage_type` / `source`
  and **no target**; its doc tells the renderer to resolve the target itself as
  "the frontmost enemy still standing when it fires." The volley
  (`player_strikes`) and the swarm (`enemies_strike`) are inner loops: one
  `Strike` per attack, retargeting after each kill.
- `combat-agency` already contracts that "battles are steppable round by round"
  (stepping round-by-round == resolving whole), and the agency layer
  (designation, potions, active triggers) lives **between** rounds.
- The prototype holds a live `Battle` and already calls `resolve_round` per
  round. The *animation* replays `battle.trace`: `reveal_strike` walks
  `trace[round_index].strikes[strike_index]`, `target_view` re-derives each hit's
  target, and `apply_strike` folds the `DamageReport` into a separate
  `ViewStats` mirror. That replay is the second source of truth the
  strike-cursor bug drifted in.
- Constraints (revised 2026-12-10): the probe's committed *result* (17 waves
  cleared, fall at 18) must hold, but trace byte compatibility is explicitly
  not a goal; 227 tests green; the core stays presentation-agnostic (plain
  data, no framework).

## Goals / Non-Goals

**Goals:**

- The core is drivable one exchange at a time; each step lands on the live
  `Battle` model as it resolves.
- The resolution API hangs off `Battle`: `step`, `resolve_round`, `resolve` —
  the free functions folded in, behavior contracts preserved.
- The battle log is self-contained: every recorded exchange names its target;
  the log replays without assumptions.
- Determinism holds across granularities: per-exchange == per-round == whole →
  same per-round trace and result.
- The prototype reads the live `Battle` for display; the replay cursor and the
  `ViewStats` mirror are retired.
- Stepping, self-contained-log, and determinism tests, additive.

**Non-Goals:**

- No relocation of between-round agency.
- No immutable-core refactor (deferred; Decision 7).
- No combat RNG, no new balance, no resolution-order change.
- No prototype UI redesign — the five-panel layout stays.
- No new capability; the spec delta is two `round-based-combat` requirements.

## Decisions

### Decision 1 — One exchange per step; the tick and snapshot stay round-level

A step is a single exchange: one poison tick, one triggered item effect, the
queued potion, one volley attack, the auto-drink, or one enemy attack. The step
machine decomposes each phase's inner loop (per-attack, per-enemy) into
individual steps in the round's exact phase order. `tick_state` and `snapshot`
are round-level bookkeeping applied at round close — not per-exchange steps —
because they run once per round and read the round's end state.

Why: Craig chose per-exchange granularity so the model changes at hit time. The
tick and snapshot are not exchanges; stepping them would let a frontend observe
a half-ticked round.

*Alternative considered:* treat each phase function as one step (coarse).
Rejected — Craig's choice is per hit, and a phase-level step would not reveal
the volley attack by attack. *(Vetoable.)*

### Decision 2 — The resolution API hangs off `Battle` (Craig, 2026-12-10)

`Battle::step(&mut self) -> StepOutcome`, `Battle::resolve_round(&mut self) ->
RoundOutcome`, and `Battle::resolve(&mut self) -> BattleResult` replace the free
`resolve_round` / `resolve_battle`. The free functions are removed, not kept as
wrappers: every call site (`gameplay.rs` ×3, `sim.rs` ×2, `playback.rs` ×2,
~60 tests) is updated in lockstep, compiler-checked. `StepOutcome` distinguishes
a mid-round `Exchange` (carrying the event just recorded) from
`RoundComplete(RoundOutcome)` — where the `RoundOutcome` says `Ongoing` (→ the
between-round agency pause) or `Victory` / `Defeat` / `Stalemate` (→ the
result). `resolve_round` becomes a loop over `step` until the round closes,
then the tick and snapshot; `resolve` stays a loop over `resolve_round`.

Why: Craig wants most functions to hang off the object they act on; `Battle`
already hangs `drink` / `use_pack_item` off itself, so this is consistent.
Folding the resolve functions in — rather than only adding `step` — avoids a
two-style API.

*Alternative considered:* a free `battle::step` beside free `resolve_round` /
`resolve_battle`. Rejected — inconsistent with the object-hanging preference.
*(Vetoable on method names — `resolve` for the whole-battle method is the open
naming call.)*

### Decision 3 — `Strike` gains a target; the log becomes self-contained (Craig, 2026-12-10)

`Strike` gains a `target` naming the combatant the strike acted on. Every
recorded exchange then names who struck and who was struck, so a consumer can
reconstruct the battle from the log without re-deriving "frontmost survivor" or
assuming anything about formation order. The step machine emits the same
recorded value on the step outcome — a thin `StepEvent` enum mirroring
`RoundLog`'s event fields (`Strike`, `ItemTrigger`, `QueuedDrink`, `AutoDrink`)
— so the prototype gets per-hit identity (which foe to flash, what to log)
without a parallel event schema.

Byte compatibility with the old trace is explicitly not a goal (Craig waived
it); the probe's committed result must hold, and the baseline is re-baselined
if output bytes shift. The text frontend keeps its current per-round lines;
surfacing the new target in text output is cosmetic and not required.

Why: the original bug *was* this assumption — the log could not say who was
hit, so the renderer guessed, and the guess drifted. Fixing the log at the root
kills the bug class; a separate event type carrying the target while `Strike`
stays target-less would leave two representations free to drift.

*Alternative considered:* keep `Strike` untouched and put the target only on
step events. Rejected — the log itself stays assumption-laden for every other
consumer (text frontend, sim, future replay/undo). *(Not vetoable — this is
Craig's explicit ask.)*

### Decision 4 — The trace stays per-round

`resolve_round` still pushes one `RoundLog` per round, grouping that round's
exchange steps. The step machine is a finer *driving* mechanism; the per-round
*recording* shape is preserved (entries now self-contained per Decision 3).
Determinism is asserted structurally — identical trace and result across
granularities — not by byte comparison against the old baseline.

Why: the probe, the text frontend, and the tests all consume the per-round
trace; keeping one log per round preserves their flow. *(Not vetoable.)*

### Decision 5 — The prototype becomes a pure projection

`playback.rs` holds the live `Battle` plus a per-round step cursor (which
exchange of the current round), retiring `round_index` / `strike_index` into
the trace and the `ViewStats` mirror. `scene.rs` reads `battle.player.combatant`
and `battle.enemies[..].combatant` directly for bars, numbers, and sprites. The
`Phase` machine (RoundHeader → Strike → RoundEnd) is preserved; the `Strike`
phase now advances the core one `battle.step()` per clock tick instead of
replaying a trace strike, and uses the step event's target for the per-hit log
line and flash. `target_view`, `apply_strike`, and `ViewStats` go away.

Why: this is the change Craig asked for — "when the core model changes, the UI
reflects that change." One source of truth (the live model) eliminates the
drift class that caused the strike-cursor bug.

*Alternative considered:* keep trace replay and only fix granularity. Rejected
— replay is inherently a second source of truth. *(The direction is requested;
the exact `scene.rs` rewiring is an implementation detail.)*

### Decision 6 — Agency stays between rounds

Designation, potion use, and active trigger firing remain between-round actions
(`combat-agency` unchanged). Per-exchange stepping makes the model observable at
hit time — which *enables* future mid-round reactivity — but this change does
not move agency.

Why: keeping agency between rounds preserves the specced `combat-agency`
contract and keeps the change smallest. Mid-round agency is a natural follow-up
once the core is steppable. *(Vetoable — scope.)*

### Decision 7 — The core stays mutable; the log is the undo/time-travel foundation (Craig, 2026-12-10)

`Battle` stays mutable; `step` mutates in place. Craig raised undo /
time-travel / going back in time as a possible future. The foundation for that
is the self-contained deterministic log (Decision 3): replay any battle from
the start and reconstruct state at any step — that works identically whether
the core is mutable or immutable. Full immutability (`step` returning a new
`Battle`, O(1) undo via a history stack) is a deliberate follow-up; the step
seam makes it a local change later.

Why mutable now: the sim is turn-based — one exchange per clock tick or input,
not per frame — and `Battle` state is tiny (a few hundred bytes), so even if
immutability were chosen, runtime cost is negligible. The performance fear that
usually argues for mutability (big per-frame state in real-time games) does not
apply here; rendering stays component-driven in the prototype regardless. The
real trade-off is architectural: a mutable core + log is the smaller change and
matches `step() -> StepOutcome`; an immutable core doubles this change's
footprint (API, frontends, tests) for an undo feature not yet specced.

*Alternative considered:* immutable core now. Viable and cheap at runtime, but
a wide refactor for a deferred feature. Deferred — revisit when undo /
time-travel is specced. *(Vetoable — scope.)*

## Risks / Trade-offs

- **Step order diverges from the phase script → trace drift → probe result
  breaks.** → The step machine follows the exact phase order; an additive test
  asserts per-exchange stepping == per-round == whole yields identical
  `RoundLog` traces and `BattleResult`; the probe result (17/18) must hold.
  Byte compatibility is waived, so a shifted baseline is a re-baseline, not a
  failure — but a changed *result* is.
- **The method fold touches ~67 call sites (~60 tests, 3 in `gameplay.rs`, 2 in
  `sim.rs`, 2 in `playback.rs`, doc references).** → Mechanical and
  compiler-checked; no runtime behavior changes. The risk is churn noise in the
  diff, not correctness.
- **Prototype rewire regresses the five-panel UI.** → `scene.rs` is large (666
  lines); verify with GPU screenshots (`PROTO_SHOT`) and `/tmp/opencode/map.sh`
  pixel checks at battle beats, preserving the phase machine.
- **Existing tests that construct `Strike` literals gain a field.** → They fail
  to compile until updated — mechanical; the compiler finds every one.

## Migration Plan

All-local jj commits (never pushed); rollback is `jj` restore.

1. Add `Strike.target` (self-contained log) and the `step` machine with
   `StepOutcome` / `StepEvent`.
2. Fold `resolve_round` / `resolve_battle` into `Battle` methods; update every
   call site (examples, prototype, tests, doc references).
3. Add stepping-equivalence tests (per-exchange == per-round == whole) and a
   self-contained-log test (every recorded strike names its target).
4. Run the probe: confirm the committed result (17/18) holds; re-baseline the
   output bytes if the richer log shifted them.
5. Rewire the prototype to a pure projection (read the live `Battle`; retire the
   cursor and `ViewStats`; use step-event targets for per-hit log/flash).
6. Verify the prototype with screenshots and pixel checks; re-run the full gate
   (fmt / clippy / tests / probe).

## Open Questions

- The exact shape of `StepEvent` (one enum mirroring `RoundLog`'s event fields
  vs. a struct per exchange kind) — an implementation detail that does not
  change the specs, the approach, or the task breakdown.
- Whether the text frontend's strike printer should surface the new target
  (cosmetic; default is no change — decide during the text-frontend task).