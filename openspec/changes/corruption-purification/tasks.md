# Tasks

## 1. Core: purification and stability effects (crates/game)

- [ ] 1.1 Add `EffectKind::Purify` and `EffectKind::Stability(i32)` to
  `items.rs`, documented in the module's existing style. Both fold elsewhere
  (state tick / itemization), so `is_triggered` stays false for them.
- [ ] 1.2 Fold `Stability` effects into `net_stability_modifier`
  (`itemization.rs`) — additive with the archetype profiles; `effective_stability`
  picks it up everywhere for free.
- [ ] 1.3 Add the purification hook: a rules function (e.g.
  `purify_equipped(state, items)`) plus the `tick_state` hook in `battle.rs`,
  ordered after degradation and before the uniqueness transition.
- [ ] 1.4 Tests: stability fold (single effect, stacking, via
  `effective_stability`); `purify_equipped` (Corrupted + charm → Blank,
  Corrupted without → None, Unique → None); tick integration (Corrupted + charm
  + signature ≥ threshold → Unique in one tick; without charm → stays
  Corrupted). The existing 95 tests pass untouched.

## 2. Frontends: corruption goes live

- [ ] 2.1 Lower `BASE_STABILITY` in both frontends (start at 70; tune — the
  corruption margin must sit under the uniqueness threshold, and containment
  (≥ 60) must stay reachable with the tuned loadout).
- [ ] 2.2 Extend the cycling drop roster to seven: a purification charm
  (`EffectKind::Purify`) and a stability item (`EffectKind::Stability`). Pick
  archetypes, weights, energy modifiers, and cycle positions; corruption should
  threaten before the charm arrives.
- [ ] 2.3 Retune for the tighter capacity (`10 + base/10` — capacity drops when
  stability drops); early waves stay legible; report the final numbers.

## 3. Tuning and reporting

- [ ] 3.1 A `--fast` run must engage corruption. Report: first corrupted wave,
  whether/when the charm saves (and the Uniqueness wave it enables), the
  stability items' effect on the margin, and what ends the run.
- [ ] 3.2 Confirm the player can see the threat: corrupted state in the trace,
  condition dropping, essence gains shrinking. Report what surfaces.

## 4. Verification

- [ ] 4.1 `cargo test` passes: the existing 95 untouched, plus new tests.
- [ ] 4.2 `cargo clippy --all --all-targets -- -D warnings` and
  `cargo fmt --all -- --check` clean.
- [ ] 4.3 `cargo run -p game --example gameplay -- --fast` shows the corruption
  arc; `cargo run -p bevy_prototype` plays without panicking.

## 5. Grounding

- [ ] 5.1 Proposal, spec deltas (stability-and-corruption MODIFIED,
  itemization ADDED), design with the decision log, and tasks recorded under
  this change.