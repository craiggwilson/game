## Context

The `game` core already resolves round-based battles and records a per-round
`trace` explicitly "for the simulation harness and a future presentation layer."
This POC is that presentation layer's smallest possible form: a text terminal
harness that replays the trace with sleeps. The goal is feedback on the *feel* of
the loop, not a shippable frontend, so every decision below biases toward the
least code that demonstrates the loop.

## Approach

- **Consume, never re-implement.** The POC calls `battle::resolve_battle`, folds
  itemization through `itemization::effective_stability` / `can_equip` /
  `affinity_bonus`, and reads the resulting `trace`. No combat math is duplicated.
- **Replay, don't stream.** Each battle is resolved instantly, then its trace is
  printed round by round with `thread::sleep` pauses. This keeps the rules pure and
  puts all pacing in the presentation.
- **Carry a little state forward.** A `Run` holds the loadout, accrued essence, and
  lifecycle state; the body (Health, shields, base attack) is rebuilt fresh each
  fight, so there is no attrition and each battle stands alone.

## Decisions

These are the judgment calls made while working unsupervised. Each notes what was
chosen, why, and how to reverse it.

1. **Home: an example, not a new crate.** Chosen: `crates/game/examples/gameplay.rs`.
   Why: zero build config, and `sim.rs` already sets the precedent that examples are
   where presentation harnesses live. Reverse: promote to a dedicated frontend crate
   once the loop is validated and a real UI is warranted.

2. **Text, not visual.** Chosen: text log. Why: you said text is fine and there is no
   art; a visual POC would need stand-in sprites and layout work that obscures the
   loop question. Reverse: rebuild the presentation in the `prototype` (Bevy) crate
   with stand-in sprites — the trace already carries everything a renderer needs.

3. **Pacing: sleeps + a `--fast` flag.** Chosen: 300 ms between strikes, 700 ms after
   each round (`STRIKE_PAUSE_MS` / `ROUND_PAUSE_MS`), and `--fast` to skip all of it.
   Why: that is the "pace the eye/brain can track" you asked for, and `--fast` both
   seeds the future speed control and makes the POC verifiable in CI. A full run is
   ~27 s paced. Reverse: tune the two constants; the real in-run speed button is
   still future work (it needs input handling, which is out of scope here).

4. **Growth comes from items, not essence.** Chosen: base stability 100, so the
   essence accrued across the run keeps the player "focused" (the capped +25% energy
   factor) the whole way; visible power comes from equipped items. Why: you asked to
   *see* growth, and the energy/corruption tension would muddy that signal. Essence
   still accrues and is shown, it just does not destabilize. Reverse: lower
   `BASE_STABILITY` (or add a corruption beat) to surface the energy-vs-stability
   tension; `sim.rs` already demonstrates corruption for that.

5. **Six stages: five drops plus a finale.** Chosen: five encounters each drop one
   item, then a final boss fought with the full loadout. Why: with five drops and
   five battles the last item would never be used; the finale guarantees every item
   (including the biggest potency one) actually appears in combat. The drop order is
   the growth curve — strike preview climbs 13 → 14 → 16 (affinity lights) → 18.
   Reverse: edit the `stages()` table; fewer stages is fine if the finale is dropped.

6. **Deterministic, no RNG.** Chosen: a fixed stage/loot sequence. Why: the core has
   no RNG by design, and a reproducible run makes the growth curve legible and the
   POC verifiable. Reverse: add seeded randomness to drops/enemies if variability is
   wanted.

7. **Weight capacity is shown but never rejects.** Chosen: every acquisition prints
   `[w/capacity]`, but at base stability 100 (capacity 20) the whole run's 10 weight
   fits, so nothing is turned away. Why: demonstrates the mechanic's numbers without
   denying the player a reward mid-POC. Reverse: lower capacity or add heavier items
   to stage a "too heavy, left behind" moment (the code path already exists and prints
   that message).

8. **Item names live beside items, not on them.** Chosen: `Item` has no name field;
   the POC pairs each `Item` with a display name in a `Loot` wrapper. Why: renaming
   the core `Item` type is a bigger change than a POC warrants. Reverse: add a name
   (or id) to `Item` if real inventory UI is built.

## Risks / follow-ups

- The POC is a spike; expect to rebuild the presentation once the loop is judged.
- The signature ends at 89, close to the uniqueness threshold (100). Fine for this
  scripted run, but a longer run would need an essence or stability adjustment.
- `--fast` is the only speed control; an in-run speed button remains future work.