## Context

Victories currently drop a scripted seven-item roster cycled by wave index and
auto-equipped; the `combat-resolution` spec's "Reward choice is presented"
scenario has been unimplemented since it was written. Craig confirmed the
shape (recorded in `brainstorming/rewards.md` §5): **1-of-3 every wave, rarity
tiers, milestones present better tiers, some milestones offer innate
abilities** — power from items and rewards, never levels.

The game around the choice is settled: waves generate deterministically until
defeat (score = waves cleared), corruption is a live threat answered by the
Era 6 Elixir or stability gear, and typical runs end around wave 10–11. This
change replaces the scripted drops with generated offers and adds innate
abilities — permanent, non-item power grants at milestones.

## Decisions

Judgment calls made while working unsupervised, with how to reverse each.

1. **First RNG: a tiny in-house PRNG, no dependency.** Offers are a pure
   function of (run seed, wave index, offer slot). Why: the core stays
   dependency-free and the whole offer path stays unit-testable; "a little
   copying is better than a little dependency." Wave generation stays RNG-free
   — its spec is untouched, randomness is confined to offers. Reversal: swap
   in a seeded `rand` crate later; the pure-function shape absorbs it.
2. **The offer pool lives in the core.** Both frontends consume identical
   offers; the frontends' scripted `drop()` roster is replaced. Why: offers
   are game data, and two sources of truth would diverge. Reversal: none
   recommended.
3. **Milestone = every fifth wave** (balance constant), drawing from the full
   pool including rare-tier options; **innate abilities at every other
   milestone** (waves 10, 20, …) — Craig said "some milestones." Why: runs end
   around wave 10–11, so a typical run sees the wave 5 and wave 10 milestones;
   tuning may shift where runs end. Reversal: the constants are single-line
   edits.
4. **Innate abilities fold into existing aggregation points** — potency
   modifier and net stability, the same places items fold. Why: no new combat
   mechanics, and corruption/containment treat innate grants like gear. An
   innate ability is permanent: no weight, no condition, never degraded.
   Reversal: a richer innate system (active abilities) if stat grants prove
   too thin.
5. **Rarity tiers: Common / Uncommon / Rare**, mapped onto the existing seven
   items; ordinary offers draw from Common+Uncommon, milestone offers may
   include Rare; tiers display on the offer. Draw weights are balance
   constants. Reversal: collapse to two tiers if three feels arbitrary.
6. **The text example auto-picks deterministically** — the first offer that
   fits weight capacity, else the first. Why: it keeps the headless oracle
   reproducible while exercising the weight check; the window is the
   interactive surface (keys 1/2/3). Reversal: interactive text selection.
7. **Fixed run seed per frontend for now.** Why: scores stay comparable and
   runs reproducible; a seed input is a later change. Reversal: add the input.
8. **No skip; an over-capacity pick is left behind.** Why: the existing
   grant behavior, and forcing a pick keeps offers meaningful. Reversal: a
   skip option if offers ever feel punitive.
9. **Luck deferred.** No stat system exists; offer quality is tier-based only.
   Luck joins offer quality when stats land.

## Risks / follow-ups

- **Innate abilities widen the combat fold surface** — additive, but they
  touch the same fold points items use; the fold must stay single-sourced.
- **Milestone tuning meets run length.** The wave 10 milestone sits at the
  edge of a typical ending (defeat at 10–11); tuning may lengthen runs or move
  the milestone cadence. Report where beats land.
- **The seed pattern is inherited.** Future combat RNG (crit/dodge/stun/
  counter) will reuse this seeded-PRNG design — keep it small and testable.
- **Pool breadth is the obvious content follow-up**; this change delivers the
  choice mechanics, not a bigger catalog.