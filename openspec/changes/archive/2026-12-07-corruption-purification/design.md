## Context

The state machine is fully wired but inert in practice: both the uniqueness and
corruption transitions fire **only from `Blank`**, uniqueness needs signature ≥
100 with containment (stability ≥ 60), and corruption fires when the signature
exceeds effective stability + 20. At the frontends' base stability of 100 the
margin (120) sits above the threshold (100), so Uniqueness always fires first
and corruption becomes unreachable — the wave-progression run ends at wave 17
on wave pressure, Unique from wave 5, signature 1261, corruption never seen.

The 2026-12-07 direction makes corruption a live threat and asks for
purification and stability rewards so builds can walk the line. Craig's
answers: no levels (power from items/rewards), 1-of-3 choices every wave with
rarity tiers (next change), repair fine but at a cost (parked), combat RNG
deferred, **purification first, reward choice after**. He left the "how to make
corruption live" lever open ("idk") — this design picks the minimal one.

## The arc this creates

With base stability below 80, the corruption margin (stability + 20) sits under
the uniqueness threshold (100), and the ordering flips:

1. Signature climbs past the margin (~wave 4-5) → **Corrupted** (uniqueness is
   not yet reachable at that signature anyway).
2. Corrupted **blocks Uniqueness** — both transitions fire only from `Blank`.
   The player is stuck: items degrade every tick, essence gains shrink
   (`effective_modifier = energy_modifier × condition / 100`), and the run's
   stated goal is out of reach.
3. A **purification charm** purifies during state progression: Corrupted →
   Blank, signature untouched. If the signature is already ≥ 100 and
   containment holds, Uniqueness fires **in the same tick** — the charm is the
   save moment. If not, the player is Blank but re-corrupts next tick (the
   margin is still under the signature) — the charm buys time, rot keeps
   accruing, until the signature catches up.
4. A **stability build** raises effective stability instead, keeping the margin
   above the signature — avoiding corruption entirely, at weight and
   archetype costs.

Two viable answers to the same threat: carry the charm and time the save, or
gear for stability and never fall. That is the "watched and balanced" dynamic.

## Decisions

Judgment calls made while working unsupervised, with how to reverse each.

1. **Purification is an equipped passive, not a use-count consumable.** A
   charm in the loadout purifies automatically during state progression. Why:
   there is no consumable inventory, and weight capacity is the existing cost
   dial — carrying the charm is the build choice. Reversal: use-count
   consumables with reward choice, if player agency per use is wanted.
2. **The purification hook sits after degradation, before uniqueness.** The
   tick's rot is paid first, then the charm opens the gate — a character at
   signature ≥ threshold becomes Unique in the same tick. Why: it makes the
   charm a save moment and keeps "degradation outlives corruption" literally
   true. Reversal: hook after uniqueness (the save slips one tick; harsher).
3. **Stability is an explicit `EffectKind`, folded into
   `net_stability_modifier`.** The existing fold is the single aggregation
   point: `effective_stability`, the corruption comparison, and uniqueness
   containment all pick it up with no new math path. Why: archetype-only
   stability gives no picked dial. Reversal: none needed — this is the natural
   carrier.
4. **Corruption goes live by lowering the frontends' base stability** (100 →
   a tuned value starting at 70). Why: it is the only lever with no new
   mechanics — margin under threshold flips the corruption-first ordering.
   Side effect accepted: weight capacity is `10 + base/10`, so capacity drops
   (20 → 17) and the run tightens; that is thematically right (less stable,
   less you can carry) and the retune absorbs it. Reversal: stability-draining
   waves as a new mechanic if the base drop feels too blunt.
5. **The roster grows 5 → 7** (charm + stability item), with cycle positions
   tuned so corruption threatens before the charm arrives. Why: the mechanics
   must be exercised in real runs, not just exist in the core. Reversal: offer
   placement comes with reward choice anyway.
6. **The spec's "consumable items" wording becomes "equipped purification
   items."** An honest delta — the charm is neither consumable nor ability
   synergy. Consumable semantics may return with reward choice.
7. **No stacking cap on stability effects this round.** Potency has one;
   stability stacking is unbounded but the roster carries one stability item.
   Add a cap constant if stacking ever becomes a problem.
8. **Degradation compounding stays as designed.** Rot shrinks essence gains,
   which slows the signature climb — a corrupted charm-carrier accrues energy
   slower while the race to Uniqueness continues. Interesting interaction, not
   a bug; tuning reports it rather than changing it.

## Risks / follow-ups

- **Base 70 sits 10 points above the containment gate (60).** Artifact-heavy
  loadouts can push effective stability under 60, turning the crossing into
  Transformed (temporary) instead of Unique. That is existing designed
  behavior, but it is tight at this base — tuning watches for it.
- **Corruption could end runs too early** if the margin drops well under the
  signature curve's pace; the tuning target is corruption engaging mid-run with
  the charm as a meaningful save, and the implementer reports where each beat
  lands.
- **Capacity 17 shifts the growth plateau earlier**; the retune re-balances
  roster weights and positions, and reports the new plateau wave.