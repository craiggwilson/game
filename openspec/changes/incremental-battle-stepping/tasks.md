# Tasks

## 1. Core: self-contained log + step machine

- [ ] 1.1 Add `target` to `Strike` in `crates/game/src/battle.rs`, naming the
  combatant the strike acted on; record it at every strike-construction site
  (volley, enemy counterattacks, poison ticks); update the struct doc to drop
  the "renderer resolves the target itself" wording; update every existing
  `Strike` literal in tests so the suite compiles. Verify with
  `cargo check -p game` and a new unit test asserting every recorded strike in
  a resolved battle's trace names a target.
- [ ] 1.2 Add `StepOutcome` (a mid-round `Exchange` carrying a `StepEvent` — a
  thin enum mirroring `RoundLog`'s event fields — versus
  `RoundComplete(RoundOutcome)`) as documented public API; verify with
  `cargo check -p game` and `cargo doc -p game` building the new items.
- [ ] 1.3 Implement `Battle::step(&mut self) -> StepOutcome` advancing one
  exchange — a single poison tick, triggered item effect, queued potion, volley
  attack, auto-drink, or enemy attack — in the round's exact phase order, with
  round position tracked so repeated calls walk the round; verify with a new
  unit test that stepping a multi-foe round to `RoundComplete` yields the same
  exchange order as that round's `RoundLog.strikes`.

## 2. Fold resolution into `Battle`; lock determinism

- [ ] 2.1 Fold the free `resolve_round` / `resolve_battle` into
  `Battle::resolve_round` / `Battle::resolve` (looping over `step` until
  `RoundComplete`, then `tick_state` + `snapshot`, pushing the same per-round
  `RoundLog`); remove the free functions; update every call site —
  `gameplay.rs` (3), `sim.rs` (2), `playback.rs` (2), the ~60 battle tests,
  and doc references (`systems.rs`). Verify with `cargo test -p game` —
  existing tests pass with mechanical call-site updates only.
- [ ] 2.2 Add a determinism-equivalence test asserting per-exchange stepping,
  per-round stepping, and whole resolve produce an identical `RoundLog` trace
  and `BattleResult` from the same starting state; verify the test passes.
- [ ] 2.3 Run the `--fast` gameplay probe: confirm the committed result holds
  (17 waves cleared, fall at 18). If the richer log shifted output bytes,
  update the committed baseline and note it in the commit description (byte
  compatibility is waived).

## 3. Prototype pure projection

- [ ] 3.1 Rewire `prototype/src/playback.rs` to hold the live `Battle` and
  drive `battle.step()` once per `Strike`-phase clock tick, retiring the
  `round_index` / `strike_index` trace cursors; use the step event's target for
  the per-hit log line and flash; verify the prototype compiles
  (`cargo check -p bevy_prototype`) and `PROTO_LOG` still shows the
  StageIntro→RoundHeader→Strike→RoundEnd→BattleEnd progression.
- [ ] 3.2 Rewire `prototype/src/scene.rs` to read the live `Battle`
  (`battle.player.combatant`, `battle.enemies[..].combatant`) directly for
  bars, numbers, and sprites, retiring `ViewStats`, `target_view`, and
  `apply_strike`; verify the five-panel layout renders via a GPU screenshot
  (`PROTO_SHOT`) and `/tmp/opencode/map.sh` pixel checks.
- [ ] 3.3 Verify the original bug is gone: capture frames during a multi-foe
  battle and confirm via `map.sh` that the non-front foes' health/shield bars
  change as steps land, not only the front enemy's.

## 4. Integration gate

- [ ] 4.1 Run the full gate — `cargo fmt --all -- --check`,
  `cargo clippy --all-targets -- -D warnings`, `cargo test --all
  --all-targets` (227+ green) — and the probe; confirm all pass.
- [ ] 4.2 Confirm the text frontend's per-round flow is unchanged:
  `fight_interactive` and `--fast` still print the same per-round progression
  (spot-check one interactive run; the probe covers `--fast`).

## Workflow follow-up

- Archive the change after implementation is complete and Craig has reviewed
  it; archiving requires user approval.
- Verify the archived result — the `round-based-combat` delta is synced into
  the main spec.