# Design

## Context

- Current arc: seed 0x55, clears 12 / falls at 13 (recorded in the
  `RUN_SEED` doc comment and `combat-rng`'s verification note). History:
  17/18 (pre-combat-rng) → 14/15 (the Rare-only experiment) → 12/13 (the
  live enemy profile).
- Budget: a flat 60 Health (`gameplay.rs` `START_HEALTH`; the maximum never
  grows — the attrition model).
- Wave curve (`balance.rs`): group 1 → 3 enemies (step 2, cap 3 — three
  enemies from wave 5); enemy Health 14 + 2/wave; enemy potency 3 + 1 per 7
  waves; enemy shields 8/layer + 1 per 4 waves; essence 6 solar + 3 lunar.
  The curve was flattened by the persistent-health re-tune "for a ~12-wave
  run" — its own doc comments say so.
- Player output at the fall: a volley of ~40 raw (physical 13 / solar 13 /
  solar 8 / lunar 6) against wave-13 foes of 38 Health + 11 shield per
  layer × 2 layers × 3 enemies.
- The chance economy: `ENEMY_CHANCES` = dodge 40 / crit 40 + crit damage
  200 / stun 20 / counter 20 (per-mille); player chances fold only from
  carried items; the six chance items are Rare-only (Craig's 2026-12-14
  pool-dilution decision), milestone-pool-only; the auto-picker (`pick_offer`)
  prefers set completions — so the arc's player never carries a chance item.
- Precedent: `2026-12-08-balance-pass` — diagnosis-driven, `skip_specs`,
  tune-one-knob-first, report every constant from → to, target a reachable
  band.

## Diagnosis (the 12-wave run, seed 0x55)

The drop is mostly enemy-side asymmetry, three compounding things:

1. **The threat multiplier.** Per enemy strike: crit 40‰ at crit damage
   200‰ → expected enemy damage ×1.4; stun 20‰ per landed strike → the
   player loses its next volley; counter 20‰ → extra enemy strikes outside
   the phase. Against the wave-13 formation (three foes of potency 3, +1
   from wave 8), expected incoming damage roughly doubles versus the
   pre-change baseline.
2. **The output blunting.** Enemy dodge 40‰ nullifies ~40% of expected
   volley attacks — the player's additive output, the very thing the item
   magnitudes build, is what gets blunted. The player's own dodge/stun/
   counter items are unreachable in the arc (Rare-only + picker), so nothing
   offsets it.
3. **The attrition arithmetic.** Budget 60; mid-run burn ~4.6/wave (the run
   enters wave 13 at 5/60 after the wave-9 belt save). With (1) + (2), the
   effective burn outruns the curve the re-tune flattened for ~12 waves —
   the run now ends where that curve expects to end. The pre-change arc
   reached 17 because enemy threat was deterministic and player output
   unblunted.

Task 1's evidence pass quantifies this per wave: Health trajectory, incoming
and outgoing per wave, chance-exchange counts per side (today: zero
player-side, visible enemy-side — e.g. the wave-13 Reaver crit).

## Decisions

All decisions are **vetoable** — Craig, flag any you reject at review.

### D1 — Target: a reachable band of ~15+ waves cleared

Restore depth toward the pre-combat-rng feel (17/18) without promising the
exact number: a band (clear ≥15, fall at the next wave) with margin, because
the precedent's lesson is that a single-point target overfits the probe
seed. The run must still read as a run: gradual attrition (no mid-run
spike), belt saves mattering, and the chance mechanics visible in the final
trace (D4).

### D2 — Knob order: threat multiplier, then values, then reachability, curve last

One family per iteration, probe after each (the precedent's "tuned first;
further knobs only if iteration shows they are needed"):

1. `ENEMY_CHANCES` — proposed halving: dodge 40→20, crit_chance 40→20,
   crit_damage 200→150, stun_chance 20→10, counter_chance 20→10. The
   mechanics stay live (visible per D4); the threat multiplier falls toward
   ×1.2.
2. Chance-item values — Craig's "way too high" flag: proposed halved combat
   chances (CritChance 150→75, CritDamage 300→150, Dodge 100→50,
   StunChance 100→50, CounterChance 100→50); Luck stays 100‰ — it feeds
   offer weights, not combat math, and halving it would also halve its
   already-modest milestone pull.
3. Reachability — move Wispwind Cloak (Dodge) to Uncommon so the
   build-aware picker can carry a counter-chance in the arc. This reopens
   Craig's 2026-12-14 Rare-only placement for that one item — the balance
   lane owns the final rarities (`combat-rng`'s verification note says so).
   The ordinary-wave pool gains one entry; the iteration loop absorbs the
   shift.
4. Only if iteration shows need: existing potency magnitudes (Craig also
   flagged "perhaps previous items" — the `Potency(300)` / `Potency(250)`
   tops of the range) or wave constants (`WAVE_HEALTH_PER_WAVE` 2, the group
   step — the curve was tuned for ~12 waves; restoring depth may need
   re-flattening, but the precedent's discipline is one knob first).

### D3 — Arc discipline

No `RUN_SEED` change — seed-shopping is rejected (`combat-rng` D11 and the
precedent). The probe must replay identically after tuning (the
determinism gate). Report every constant moved from → to with the trajectory
before and after (the precedent). No retune beyond what D1 requires.

### D4 — Visibility evidence gate

The final arc's trace contains at least one chance exchange from either
side (crit / dodge / stun / counter), recorded in the change's verification
note — so "the symmetric mechanics are live in play" (Craig's veto) stays
true after the numbers come down. If halving makes the mechanics invisible,
raise the floor until one exchange appears in a typical run.

## The tuning loop

Probe (`--fast`, EOF) → record the trajectory → move one knob family →
probe → repeat until D1's band holds with D4's evidence, or the knob order
is exhausted without reaching the band and Craig is asked. Every iteration's
constants and trajectory land in the verification note.

## Risks / Trade-offs

- [Overfitting to seed 0x55] → the target is a band with margin; the probe
  is a demo arc, not a balance contract.
- [Halving everything makes the mechanics invisible] → D4's evidence gate;
  iterate until visible but not dominant.
- [The rarity move dilutes the ordinary-wave pool again] → one entry; the
  loop absorbs it; recorded as reopening the 2026-12-14 experiment for that
  item.
- [Wave-curve knobs touch the attrition feel] → the monotonic/uncapped
  invariants hold by construction and the wave tests pin them; the curve
  knob is last, not first.
- ["Too high" may mean the existing items, not just the new batch] → D2
  knob 4 exists for exactly that; the loop's escalation path surfaces it.

## Migration Plan

None — constants and content magnitudes only; no save-format change;
rollback is a revert of the change's commits.

## Open Questions

None that defer: the deferrable unknowns (the exact final numbers) are the
iteration loop's output, recorded per the precedent.