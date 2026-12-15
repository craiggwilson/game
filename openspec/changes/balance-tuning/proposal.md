# Proposal

## Why

`combat-rng` shipped the symmetric chance mechanics and re-baselined the
seed-0x55 demo arc from 17 cleared / defeat 18 to **12 cleared / defeat 13**.
Craig flagged both halves of Phase 4's remainder during that work: the item
percentages are "way too high", and the arc got shorter. The diagnosis
(design.md) shows the drop is asymmetric: the live `ENEMY_CHANCES` profile
(dodge 40‰, crit 40‰/200‰, stun 20‰, counter 20‰) roughly doubles the enemy
threat multiplier while enemy dodge blunts ~40% of the player's additive
volley — and the arc's player can never carry a counter-chance item (the
batch is Rare-only, milestone-pool-only, and the build-aware auto-picker
prefers set completions). The wave curve itself was flattened by the
persistent-health re-tune "for a ~12-wave run"; depth now hinges on the
chance economy, not the curve.

## What Changes

- **Target trajectory** (design D1, vetoable): restore seed-0x55 to a
  reachable band of ~15+ waves cleared, keeping the chance mechanics visible
  (D4's evidence gate) and the run reading as a run — gradual attrition,
  belt saves mattering.
- **Knob order, one family per iteration** (design D2, vetoable): (1)
  `ENEMY_CHANCES` threat multiplier — proposed halving (dodge 40→20, crit
  40→20 / crit damage 200→150, stun 20→10, counter 20→10); (2) the six
  chance-item values — Craig's "too high" flag — proposed halved combat
  chances (crit chance 150→75, crit damage 300→150, dodge/stun/counter
  100→50), luck kept at 100‰; (3) reachability — move one chance item
  (proposed: Wispwind Cloak, dodge) to Uncommon so the arc's player can
  carry counter-chances; (4) only if iteration shows need: existing potency
  magnitudes or wave constants.
- **Report every constant moved**, from → to, with the trajectory before and
  after (the balance-pass precedent). No retune beyond what the target
  requires.
- **Arc discipline** (design D3): no `RUN_SEED` change (seed-shopping is
  rejected — precedent), the probe must replay identically after tuning, and
  the target is a band, not a point (the precedent's overfitting lesson).

## Capabilities

None — the change declares `skip_specs: true`: magnitudes are content, wave
scaling stays monotonic and uncapped (wave-progression's own requirements
hold by construction), the chance mechanics are already specced
(`combat-chances`), and the auto-picker is presentation code (the
gameplay-poc / balance-pass precedent).

## Impact

- `crates/game/src/balance.rs` (the `ENEMY_CHANCES` profile; wave constants
  only if knob 4 is reached).
- `crates/game/src/reward.rs` (the six chance-item values; one rarity move).
- `crates/game/examples/gameplay.rs` (the `RUN_SEED` doc comment re-baseline
  at the end; no harness change otherwise).
- No core behavior change, no auto-picker change (the rarity move is the
  reachability lever), no save/meta change, no new dependency.

## Out of Scope

- **Enemy damage-type variety** — enemies still deal physical only; the
  resistance sets' dead-weight defense remains a future-content change (the
  balance-pass finding, still open).
- **Auto-picker changes** — the picker stays set-first; reachability is the
  rarity lever.
- **New mechanics**, save/meta changes, and the dead-player-revives-via-
  auto-drink hole (recorded in `combat-rng`'s workflow follow-up).