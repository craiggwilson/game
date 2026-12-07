## Why

The loop — fight, win, loot, grow — is validated in both text and window, but
both play a hand-authored six-stage table: the run ends after a fixed number of
battles, difficulty is static, and the question a roguelite asks — "how far can
you go?" — has no answer. This change delivers the roadmap's next item (Phase 2:
enemy spawning and wave progression), turning the demo into a real run with a
definite end and a score to beat.

## What Changes

- Adds a **`wave` module to the `game` core**: pure, deterministic encounter
  generation from a wave index — formation size, enemy stats, and enemy names
  scale per balance-module constants, with no RNG.
- Adds the **scaling-curve constants** to `balance.rs`.
- The **text example and the Bevy prototype play generated waves** instead of
  the scripted stage table: waves continue until the player falls, and the
  epilogue reports how far the run got.
- Loot keeps dropping on each victory (the scripted roster cycles), so player
  growth stays bounded by weight capacity while wave difficulty grows without
  bound — the run ends in defeat, and the distance traveled is the score.

## Out of Scope

- **Reward choice (pick 1-of-N).** Drops remain scripted and auto-equipped; a
  selection UI and reward offers are the next change.
- **No new item types, slots, or inventory depth.**
- **No frontend graduation.** No menus, run lifecycle, or settings beyond the
  existing speed/pause keys.
- **No new corruption mechanics.** Generated runs will naturally surface the
  energy/corruption arc (essence accrues, signature climbs, corruption rules
  engage); no purifiers or stability-scaling are added here to manage it.
- **No persistence or meta-progression** (best-score records, unlocks).
- **No changes to combat, itemization, or corruption behavior** — the existing
  91 tests must pass untouched; the new module and constants are additive.