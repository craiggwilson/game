# Tasks

Builds on `combat-agency` (the between-round seam retreating hangs from —
land that first). Small by design: the seam exists; this adds one ending and
one run-level bound.

**Revision (2026-12-09):** Craig reviewed the shipped semantics — retreat
"shouldn't mean 'skip the wave.' The wave that was retreated from has to be
repeated." Decision 1 revised: retreat ends the fight and the wave repeats
(same encounter re-fought, no wave-counter advance); the once-per-run bound
stays (Craig: "let's leave it as 1 per run for now"; the acknowledged scouting
loop is deferred). Tasks 2.2, 2.3, 3.2, and 4.1 are reworded and reopened
until the frontends, tests, and docs match.

## 1. Core: the retreat ending (crates/game)

- [x] 1.1 `BattleResult` gains a `Retreated` variant (doc comment: the player
  withdrew between rounds; neither side eliminated).
- [x] 1.2 A pure retreat seam: the battle ends as retreated — designation and
  queue are dropped, the trace ends mid-fight, no further rounds resolve.
  `resolve_round`/`resolve_battle` never produce `Retreated` on their own
  (design decision 4).

## 2. Frontends

- [x] 2.1 Run state: each frontend's `Run` tracks the retreat as spent (once
  per run, design decision 2); the spent state rides the run, not the core.
- [ ] 2.2 Text example: `r` in the between-round prompt (both settings — the
  prompt exists in both already); retreat prints the outcome, the run loop
  treats `Retreated` as continue-without-reward (the wave repeats — the same
  encounter is re-fought, no wave-counter advance); a spent retreat is refused
  with a message; `--fast` never retreats and the committed arc stays
  byte-stable.
- [ ] 2.3 Prototype: `R` during `StepWait` retreats (both settings); the
  banner shows whether the retreat is spent; the run re-fights the same wave
  without a reward. Keep the resolved-trace playback as the default shape.

## 3. Tests

- [x] 3.1 Core: retreat ends the battle (no further rounds resolve);
  designation/queue dropped; resolution alone never yields `Retreated`.
- [ ] 3.2 Example run-continuation: a retreat repeats the wave with no reward
  choice (same encounter re-fought, no wave-counter advance), keeps Health and
  pre-retreat essence, and a second retreat is refused; the existing committed
  arc stays green.
- [x] 3.3 The existing core + example tests stay green — list any legitimate
  adjustments (the `BattleResult` variant touches its matches).

## 4. Docs

- [ ] 4.1 Update `openspec/brainstorming/game_design.md` (the agency layer is
  complete: retreating shipped — the wave repeats, not advances; auto-throwing
  and trigger-item active use remain deferred; the scouting consideration is
  recorded) to reflect the shipped layer.