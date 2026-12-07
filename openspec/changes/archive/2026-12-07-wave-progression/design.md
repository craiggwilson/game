## Context

Both frontends (the text example and the Bevy window) play a hand-authored
six-stage table: fixed encounters, scripted drops, a definite end after six
battles. The loop is validated; what's missing is the *run*. The roadmap's next
unchecked item — enemy spawning and wave progression — replaces the table with
generated encounters whose difficulty scales until the player falls. The core's
design constraints carry over: pure functions over plain data, exact integer
per-mille math, no RNG, all tuning constants in `balance.rs`.

## Approach

- **Generation is a pure function of the wave index.** `generate_wave(index)`
  returns a formation (enemies with names, Health, shields, potency, essence)
  derived only from the index and balance constants. No RNG, no run state, no
  allocation surprises — trivially testable and reproducible across frontends.
- **Frontends swap the table for the generator.** The example and the window
  keep their playback machinery; only the source of `Stage`s changes. A run
  proceeds wave after wave until a non-victory, then the epilogue reports waves
  cleared and the loadout reached.
- **Growth stays bounded, difficulty doesn't.** Loot keeps dropping per victory
  (the five-item roster cycles); weight capacity caps the loadout, so player
  power plateaus while wave stats climb without bound. Defeat is guaranteed,
  and the wave reached is the score.

## Decisions

Judgment calls made while working unsupervised, with how to reverse each.

1. **Deterministic generation, no RNG.** Chosen: waves are a pure function of
   the index; variety comes from pattern/curve shape, not chance. Why: the core
   is deliberately RNG-free, and reproducible runs make the difficulty curve
   testable and the score comparable. Reverse: add a seeded generator if
   variability is wanted — the pure-function shape accommodates it.

2. **All waves generated, starting at wave 1.** Chosen: the scripted six-stage
   table is replaced entirely; early waves are tuned to read like the old
   opening (a lone weak foe, then small groups). Why: two sources of encounters
   (curated + generated) is more machinery than the spike needs, and the old
   numbers remain in history as the tuning reference. Reverse: keep the curated
   opening as waves 1–6 if the generated opening feels flat in review.

3. **Unbounded scaling against bounded growth.** Chosen: wave enemy stats and
   counts grow per a balance-defined curve with no cap; the loadout plateaus at
   weight capacity. Why: that combination *is* the roguelite question — runs end
   in defeat, and "how far?" becomes meaningful. Reverse: cap scaling for an
   endless-but-survivable mode if that's ever wanted.

4. **Loot still drops every victory; the roster cycles.** Chosen: the same five
   items, repeated, gated by the existing weight-capacity check. Why: it needs
   no new content, and the POC's dormant "too heavy, left behind" path finally
   fires — growth visibly plateaus, which makes the difficulty curve legible.
   Reverse: reward choice (pick 1-of-N) replaces this in the next change.

5. **Embrace the energy/corruption arc.** Chosen: don't cap essence or add
   stabilizing mechanics. Long runs accrue essence, the signature climbs toward
   and past effective stability, and the core's existing corruption rules
   engage (potency bonus, item degradation, control loss). Why: that tension is
   the game's designed "Uniqueness Path"; the short POC punted on it, and real
   runs should surface it. Tuning must keep it from dominating the early waves.
   Reverse: add purifiers or stability scaling if corruption ends runs too
   abruptly in review.

6. **Generation lives in the core.** Chosen: a new pure `wave` module in
   `crates/game`, with constants in `balance.rs`; both frontends consume it.
   Why: encounter generation is game logic, and the core/presentation split is
   the architecture's stated contract. Reverse: none recommended — putting it in
   a frontend would strand it from tests and the other frontend.

7. **Stalemate ends the run.** Chosen: a non-victory result (defeat or
   stalemate at `MAX_BATTLE_ROUNDS`) ends the run, as the POC already treats
   non-victories. Why: with escalating waves, stalemates become possible;
   treating them as survivable would let a run stall forever. Reverse: a
   stalemate-reward rule if that's ever designed.

## Risks / follow-ups

- **Tuning is iterative.** The corruption arc can shorten runs more than raw
  wave scaling (degradation compounds); the two must be tuned together, and the
  implementer reports where defeat actually lands and why.
- **Run length target is a judgment call.** Aim for a `--fast` run that reaches
  defeat in a satisfying number of waves — not 2, not 500. The exact figure is
  a review question, not a blocker.
- **Reward choice is the obvious next change**; wave-progression deliberately
  leaves drops scripted so the two don't entangle.