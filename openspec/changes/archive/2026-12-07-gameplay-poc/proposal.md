## Why

The core rules are built and unit-tested, but nobody has *seen* the game. Before
investing in presentation (visuals, UI, input), we need to feel whether the core
loop is fun: fight an encounter, win, acquire an item, grow stronger, move on to a
harder fight. This change builds a throwaway proof of concept to answer that
question and to surface the gameplay decisions (pacing, growth curve, how items
read in the moment) that a real frontend will inherit.

## What Changes

- Adds a **text-based gameplay POC** as a runnable example
  (`crates/game/examples/gameplay.rs`), driven entirely by the `game` core's public
  rules. Nothing in the core is modified.
- The POC plays a scripted run of encounters. Each battle resolves through the real
  round-based combat (`battle::resolve_battle`) and its `trace` is replayed to the
  terminal with paced sleeps, so the fight unfolds at a readable pace.
- Winning an encounter drops a scripted item from a fake roster; the item is
  equipped if it fits the weight capacity, and the next fight is stronger.
- A `--fast` flag skips the pacing sleeps for quick verification.

## Out of Scope

- **No visuals or art.** The POC is text-only; a visual frontend (with stand-in
  sprites) is a later decision in the `prototype` crate.
- **No inventory UI, item selection, or player choice.** Drops are scripted and
  auto-equipped; the POC shows the loop, not the menu.
- **No randomness.** The run is deterministic so the growth curve is reproducible.
- **No in-run speed control.** `--fast` is a start-time flag; a real speed button
  (mid-run input) is future work.
- **No persistence, no sound, no input handling.**
- **No changes to the core crate.** The POC consumes the existing rules; it does not
  alter balance, combat, or itemization behavior, so there is no spec delta against
  the existing capabilities.