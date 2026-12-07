# Tasks

## 1. Core: purification and stability effects (crates/game)

- [x] 1.1 Add `EffectKind::Purify` and `EffectKind::Stability(i32)` to
  `items.rs`, documented in the module's existing style. Both fold elsewhere
  (state tick / itemization), so `is_triggered` stays false for them.
- [x] 1.2 Fold `Stability` effects into `net_stability_modifier`
  (`itemization.rs`) — additive with the archetype profiles; `effective_stability`
  picks it up everywhere for free.
- [x] 1.3 Add the purification hook: a rules function (e.g.
  `purify_equipped(state, items)`) plus the `tick_state` hook in `battle.rs`,
  ordered after degradation and before the uniqueness transition.
- [x] 1.4 Tests: stability fold (single effect, stacking, via
  `effective_stability`); `purify_equipped` (Corrupted + charm → Blank,
  Corrupted without → None, Unique → None); tick integration (Corrupted + charm
  + signature ≥ threshold → Unique in one tick; without charm → stays
  Corrupted). The existing 95 tests pass untouched.

## 2. Frontends: corruption goes live

- [x] 2.1 Lower `BASE_STABILITY` in both frontends (start at 70; tune — the
  corruption margin must sit under the uniqueness threshold, and containment
  (≥ 60) must stay reachable with the tuned loadout). Tuned to 60: at base 70
  the corruption window (margin 94 vs threshold 100) is narrower than one
  kill's essence jump (~18), so a tick crossing the margin always overshoots
  the threshold and Uniqueness wins; base 60 puts the margin at 84 and the
  first wave-5 tick lands at signature 90, inside the window. Capacity is
  `10 + 60/10 = 16`.
- [x] 2.2 Extend the cycling drop roster to seven: a purification charm
  (`EffectKind::Purify`) and a stability item (`EffectKind::Stability`). Pick
  archetypes, weights, energy modifiers, and cycle positions; corruption should
  threaten before the charm arrives. Lodestone (Physical, +10 stability) at
  position 5 and Era 6 Elixir (Magic, Purify) at position 6, so corruption
  engages at wave 5 and the charm saves at wave 7.
- [x] 2.3 Retune for the tighter capacity (`10 + base/10` — capacity drops when
  stability drops); early waves stay legible; report the final numbers. The
  first four drops are unchanged; capacity 16 means the first repeat (Iron
  Sword at wave 8) is the first "too heavy, left behind", with the growth
  plateau partial (Arcane Focus repeat still fits at wave 9, 15/16).

## 3. Tuning and reporting

- [x] 3.1 A `--fast` run must engage corruption. Report: first corrupted wave,
  whether/when the charm saves (and the Uniqueness wave it enables), the
  stability items' effect on the margin, and what ends the run. Corrupted at
  wave 5 (signature 90 past the margin 84); Era 6 Elixir saves at wave 7
  (purified and Unique in the same tick, signature 165); Lodestone lifts
  effective stability 64 → 74 (margin 84 → 94) but arrives after corruption
  already engaged; the run ends at wave 11 on wave pressure (defeat), not
  corruption.
- [x] 3.2 Confirm the player can see the threat: corrupted state in the trace,
  condition dropping, essence gains shrinking. Report what surfaces. The
  trace shows `state: Corrupted` every round of waves 5–6, and essence gains
  shrink as condition degrades (54 at full condition → 50 → 43). Item
  condition itself is not printed in the trace — its effect (shrinking gains)
  is the visible signal.

## 4. Verification

- [x] 4.1 `cargo test` passes: the existing 95 untouched, plus new tests.
  100 passed, 0 failed.
- [x] 4.2 `cargo clippy --all --all-targets -- -D warnings` and
  `cargo fmt --all -- --check` clean.
- [x] 4.3 `cargo run -p game --example gameplay -- --fast` shows the corruption
  arc; `cargo run -p bevy_prototype` plays without panicking.

## 5. Grounding

- [x] 5.1 Proposal, spec deltas (stability-and-corruption MODIFIED,
  itemization ADDED), design with the decision log, and tasks recorded under
  this change.