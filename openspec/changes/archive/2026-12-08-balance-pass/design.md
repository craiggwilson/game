## Context

The demo arc is the balance instrument: `cargo run -p game --example gameplay
-- --fast` plays a full seed-0x55 run with an auto-picker, so its trajectory
(waves cleared, sets completed, corruption beats, defeat wave) is what "reads
as intended" means. After `catalog-expansion` it reads 11 waves cleared,
defeat wave 12 — down from 33/34 before the pool grew. This change diagnoses
why and retunes toward a target trajectory.

> **Superseded (2026-12-08):** the `persistent-health` change made Health
> persist across waves and re-tuned the balance, retiring this fresh-body
> committed trajectory (clear 11, defeat 12 no longer reproduces). The current
> arc is recorded in the `persistent-health` change's design.

## Diagnosis (the 11-wave run, seed 0x55)

1. **The auto-picker has no build intent.** `pick_offer` takes the *first*
   offer that fits, in random draw order. Result: 13 rewards taken, one set
   completed (Massive Rift), resistances scattered across lunar/solar/none,
   and two good items (Rift Edge — solar 8; Era 6 Elixir — purify) squired to
   the pack and never used. The old 33-wave run survived on a Petrificant
   snowball the picker happened to assemble; the new pool's order produced a
   different, weaker accident.
2. **Enemy Health scaling is the wall.** Wave 12: 3 enemies × (80 Health +
   10/10 shields) ≈ 300 effective HP, growing ~18/wave (3 × +6). Item damage
   is additive and small (+100–200‰ on a ~10 base potency). The picker's
   loadout dealt ~38/round and could not chew through wave 12 before its 30
   Health + 16 shields wore down.
3. **Resistance picks defended nothing.** Every generated enemy carries a
   single **Physical** attack (`EnemyEntry::new`). The run stacked +5 lunar
   and +2 solar resistance — zero value against physical-only foes. The old
   run's Petrificant (+4 physical) was the only resistance that mattered.
   This is a content gap, not a tuning bug: see decision 6.

## Decisions

Judgment calls made while working unsupervised, with how to reverse each.

1. **The target trajectory: clear ≥20, defeat wave 22–30.** A run should show
   two-to-three rewards phases of growth, at least one completed set, a
   corruption or Uniqueness beat, and an honest death — long enough to read
   as a run, short enough to loop in seconds with `--fast`. The 33-wave
   snowball is *not* the target (it was an accident of one set); 11 is too
   short to show a build. Reversal: any trajectory Craig names.

   **Revision (2026-12-08, accepted by Craig): the band proved
   unreachable, and the target is the reachable arc** — seed 0x55 `--fast`
   clears ~11 waves, defeat wave 12, ≥1 set completed equipped, corruption
   and Uniqueness beats. Evidence: the build-aware picker never exercises a
   reorder on this seed (every pick is a draw-order tie or the only fit);
   `WAVE_HEALTH_PER_WAVE` probes 6→4→2→1 gained only 11→11→13→15 waves
   (the wall is potency-vs-fixed-HP, not enemy Health); the ×2 corruption
   clamp halves DPS exactly at the wave-12 three-enemy wall (lost by ~6
   enemy HP at slope 4); seed 0x56 runs 9 waves, so it is structural, not
   seed luck; and the one resistance that works — physical (Petrificant) —
   cannot be assembled from a 42-item random pool (body/necklace fill with
   other sets first, rings hit weight capacity). The remaining decision-3
   knobs act on non-binding quantities, so no further constants moved. The
   picker is kept: it is correct harness behavior that matters once offers
   become set-completable (future content / enemy variety).
2. **The auto-picker becomes build-aware — in the example, not the core.**
   Scoring among offers that fit: completes a set (the offer's set already has
   one equipped member, and the threshold is two) > extends a started set >
   fits anything; ties keep draw order. The `Item.set` field and
   `catalog::definition` already expose everything needed; no core change, no
   new RNG. Why: a random picker cannot demonstrate builds, and the arc is the
   demo's only balance instrument. Reversal: keep the dumb picker and tune
   constants alone (the trajectory target may then be unreachable).
3. **Enemy Health slope first: `WAVE_HEALTH_PER_WAVE` 6 → 4.** One constant,
   the steepest growth term, and the no-cap "a run must eventually end" design
   holds (wave.rs's own tests assert monotonicity, which survives). Try the
   picker alone first, then this; further knobs (base Health 14, group step,
   offer weights 6/3/1, set magnitudes) only if iteration shows they are
   needed — fewest constants touched wins. Reversal: any constant is a
   one-line edit.
4. **Untouched by default:** `RUN_SEED`, the draw mechanics (purely random,
   settled), offer weights, set-bonus magnitudes, weight capacity, corruption
   constants, the player baseline (30 Health / 8+8 shields, items-only
   growth). Reversal: name them.
5. **`skip_specs: true` — no spec deltas.** Tuning constants and
   example-harness logic change no specced behavior: wave scaling stays
   monotonic and uncapped (wave-progression's own requirements), the picker is
   presentation code (gameplay-poc precedent), and magnitudes are content.
   Reversal: if the picker or a scaling rule were specced, add the delta.
6. **Finding, out of scope: enemy damage-type variety.** Moonveil (lunar) and
   Emberguard (solar) resistances defend against damage types no enemy deals
   today; the catalog now has resistance sets for all three types, but the
   offense side is physical-only. Enemy variety (mixed damage types per wave
   family) is a wave-generation *behavior* change needing its own change and
   spec delta — not tuning. Until then those two sets are forward investment.
   Reversal: a future `enemy-variety` change.

## The tuning loop

1. Build the build-aware picker; replay the arc; record the trajectory.
2. If short of the target, move `WAVE_HEALTH_PER_WAVE` (6 → 4 first); replay;
   record.
3. Only if still short, move the next knob in decision 3's order — one at a
   time, replaying between moves.
4. Stop at the first trajectory inside the target band. Every constant moved
   is reported from → to with the trajectory at each step. The 154 tests stay
   green; adjustments to constant-asserting tests are listed, not hidden.