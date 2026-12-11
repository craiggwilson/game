# Proposal

## Why

The combat core resolves each round atomically: `resolve_round` runs the poison
ticks, item effects, the queued potion, the player's volley, the auto-drink, the
enemy counterattacks, and the state tick in one call, landing a per-round
`RoundLog` on `battle.trace`. The prototype UI then *animates* that frozen trace
by replaying it with a cursor — re-deriving each strike's target ("the frontmost
enemy still standing") and mirroring stats into a separate `ViewStats`. That
replay is not a projection of the model; it is a second source of truth that
drifted — the strike-cursor bug drew only round 0, so a multi-foe wave never
visibly took damage even though the core kept clearing it.

The log itself encodes the same assumption: `Strike` records who struck but not
who was struck — its doc tells the renderer to resolve the target itself. A log
that cannot be replayed without assumptions is the root of the drift class.
Craig called this out (2026-12-10): the log must emit enough information that
anything could visualize and reconstruct the battle without guessing.

Round-by-round stepping already exists: `resolve_battle` is a loop over
`resolve_round`, and `combat-agency` specs that "battles are steppable round by
round." But the granularity is the *round*, so the live `Battle` model only
changes at round boundaries. To make the UI a pure projection — "when the core
model changes, the UI reflects that change" — and to reveal each hit as it
lands, the core needs finer steps. Craig chose this direction (2026-12-10): a
core that is incrementally steppable at exchange granularity, with instant
resolve as a loop over the same steps, driven by methods on `Battle` rather
than free functions.

## What Changes

- **Exchange-level stepping.** The core gains a step machine in which one step
  is one exchange — a single poison tick, item effect, queued potion, volley
  attack, auto-drink, or enemy counterattack. Each step is applied to the live
  `Battle` model as it resolves, so a frontend reading the model sees each hit
  land.
- **The resolution API hangs off `Battle`.** `Battle::step` joins round and
  whole-battle resolution as methods: the free `resolve_round` / `resolve_battle`
  functions fold into `battle.resolve_round()` / `battle.resolve()`. This is an
  API reshuffle — the free functions are removed, and every in-repo call site
  (`gameplay.rs`, `sim.rs`, the prototype, ~60 battle tests) is updated in
  lockstep. Their behavior contracts — the per-round `RoundLog` trace,
  `BattleResult`, round-by-round determinism — are preserved.
- **The battle log becomes self-contained.** `Strike` gains a target: every
  recorded exchange names the combatant it acted on, so a consumer can
  reconstruct the battle from the log without re-deriving targeting. Byte
  compatibility with the old trace is explicitly not a goal; the probe's
  committed *result* (17 waves cleared, fall at 18) must hold, and the baseline
  is re-baselined if output bytes shift.
- **Determinism holds across granularities.** Stepping per exchange, stepping
  per round, and resolving whole produce the same per-round trace and the same
  result.
- **The core stays mutable; the log is the source of truth.** Undo,
  time-travel, and reconstruction run through replaying the self-contained log.
  Full immutability is a deliberate follow-up through the same step seam
  (design.md, Decision 7).
- **The prototype becomes a pure projection.** `playback.rs` / `scene.rs` read
  the live `Battle` each frame — bars, numbers, and sprites reflect
  `battle.player` and `battle.enemies` directly. The replay cursor
  (`round_index` / `strike_index`) and the `ViewStats` mirror are retired; the
  stepper advances one step at a time on a clock.
- **Spec delta.** `round-based-combat` gains the exchange-level incremental
  stepping requirement and the self-contained-log requirement.

## Out of Scope

- **Between-round agency moves.** Designation, potions, and active trigger use
  stay between rounds, exactly as `combat-agency` specs them. Exchange stepping
  *enables* future mid-round reactivity but does not relocate agency in this
  change.
- **An immutable battle core.** The state model stays mutable; immutability (or
  a snapshot stack) is a follow-up the step seam makes local.
- **The text frontend's per-round flow.** `gameplay.rs` keeps printing the same
  per-round progression through the method API; output bytes may shift where
  the richer log is surfaced, and the probe re-baseline is accepted.
- **Combat RNG.** Still deferred; the step machine preserves the existing
  deterministic resolution order.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `round-based-combat`: adds two requirements — (1) the combat core is
  incrementally steppable at exchange granularity: each step is one exchange,
  applied to the live model as it resolves, instant resolve is a loop over the
  same steps, and determinism holds across stepping granularities; and (2) the
  per-round log is self-contained: every recorded exchange names the combatant
  it acted on, so the log replays without re-deriving targeting. The existing
  round-by-round structure and `combat-agency`'s between-round agency contract
  are preserved: round stepping becomes a grouping of exchange steps.

## Impact

- **`crates/game/src/battle.rs`**: add `target` to `Strike`; decompose
  `resolve_round`'s phase sequence into a step machine; add `Battle::step` +
  `StepOutcome`; fold `resolve_round` / `resolve_battle` into `Battle` methods
  (free functions removed); update the ~60 in-file test call sites.
- **`crates/game/examples/gameplay.rs`, `crates/game/examples/sim.rs`**: switch
  to the method API; `fight_interactive` and `--fast` keep the same per-round
  flow.
- **`prototype/src/playback.rs`, `prototype/src/scene.rs`**: pure-projection
  rewire — read the live `Battle` each frame, retire the cursor and `ViewStats`,
  pace steps on a clock, and use the step event's target for per-hit log and
  flash.
- **Probe**: the committed result (17 waves, fall at 18) must hold; the output
  baseline is re-baselined if the richer log shifts bytes (byte compatibility
  is waived).
- **Tests**: 227 green; call-site updates are mechanical (compiler-checked);
  stepping, self-contained-log, and determinism tests are additive.