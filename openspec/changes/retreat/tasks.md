# Tasks

Builds on `combat-agency` (the between-round seam retreating hangs from —
land that first). Small by design: the seam exists; this adds one ending and
one run-level bound.

## 1. Core: the retreat ending (crates/game)

- [ ] 1.1 `BattleResult` gains a `Retreated` variant (doc comment: the player
  withdrew between rounds; neither side eliminated).
- [ ] 1.2 A pure retreat seam: the battle ends as retreated — designation and
  queue are dropped, the trace ends mid-fight, no further rounds resolve.
  `resolve_round`/`resolve_battle` never produce `Retreated` on their own
  (design decision 4).

## 2. Frontends

- [ ] 2.1 Run state: each frontend's `Run` tracks the retreat as spent (once
  per run, design decision 2); the spent state rides the run, not the core.
- [ ] 2.2 Text example: `r` in the between-round prompt (both settings — the
  prompt exists in both already); retreat prints the outcome, the run loop
  treats `Retreated` as continue-without-reward (wave advances, next wave
  begins); a spent retreat is refused with a message; `--fast` never retreats
  and the committed arc stays byte-stable.
- [ ] 2.3 Prototype: `R` during `StepWait` retreats (both settings); the
  banner shows whether the retreat is spent; the run continues to the next
  wave without a reward. Keep the resolved-trace playback as the default shape.

## 3. Tests

- [ ] 3.1 Core: retreat ends the battle (no further rounds resolve);
  designation/queue dropped; resolution alone never yields `Retreated`.
- [ ] 3.2 Example run-continuation: a retreat advances the wave with no
  reward choice, keeps Health and pre-retreat essence, and a second retreat
  is refused; the existing committed arc stays green.
- [ ] 3.3 The existing core + example tests stay green — list any legitimate
  adjustments (the `BattleResult` variant touches its matches).

## 4. Docs

- [ ] 4.1 Update `openspec/brainstorming/game_design.md` (the agency layer is
  complete: retreating shipped; auto-throwing and trigger-item active use
  remain deferred) to reflect the shipped layer.