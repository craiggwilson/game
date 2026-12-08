## Why

The `catalog-expansion` pool growth (18 → 42) swung the seed-0x55 demo arc
from 33 waves cleared to **11** (defeat wave 12). Craig approved the deferred
balance pass: make the demo run read as intended. The diagnosis (design.md)
shows the swing is not the new items being weak — it is three compounding
things: an order-random auto-picker with no build intent, enemy Health scaling
(+6/wave/enemy, 3 enemies from wave 5) outrunning additive item damage, and
resistance picks defending damage types no enemy currently deals.

## What Changes

- **The target trajectory** (design decision 1, revised 2026-12-08): the
  originally proposed band (clear ≥20, defeat 22–30) proved unreachable on
  seed 0x55 — structural, not tuning (see decision 1's revision for the
  probe evidence). The accepted target is the reachable arc: ~11 waves
  cleared, defeat wave 12, ≥1 set completed equipped, corruption and
  Uniqueness beats — a run that reads as a run.
- **A build-aware auto-picker** in the text example (presentation code, not
  core): among offers that fit, prefer one that completes a set (two equipped
  members), then one that extends a set already started, then anything that
  fits. Deterministic — no new RNG.
- **Enemy Health slope**: `WAVE_HEALTH_PER_WAVE` 6 → 4 (one constant; the
  no-cap, runs-eventually-end design holds). Tuned first; further knobs
  (base Health, group step, offer weights, set magnitudes) only if iteration
  shows they are needed.
- **Report every constant moved**, from → to, with the trajectory before and
  after. No retune beyond what the target requires.

## Out of Scope

- **Enemy damage-type variety** — all enemies deal physical only today, which
  makes the Moonveil (lunar) and Emberguard (solar) resistance sets dead
  weight on defense. Enemy variety is future content with its own change
  (it is a wave-generation behavior change, not tuning). Recorded in design.md
  as a finding.
- **No new mechanics, no RUN_SEED change, no draw-mechanics change** — the
  offer draw stays purely random; weights stay unless iteration proves
  otherwise.
- **No player-baseline change** — 30 Health, 8/8 shields, items-only growth is
  the design.
- **No spec deltas** — tuning constants and example-harness logic change no
  specced behavior (design decision 5).