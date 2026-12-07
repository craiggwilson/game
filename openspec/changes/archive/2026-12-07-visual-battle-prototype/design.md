## Context

The text POC established the presentation contract: resolve each battle with
`battle::resolve_battle`, then replay the resulting `trace` at a readable pace.
Its `Run`/`Stage`/`Loot` structure, carry-forward model, and scripted drop table
are proven and reusable as-is. The `prototype` crate exists but is scaffolding
(a camera and a test rectangle). This change turns that scaffolding into a
windowed playback of the same run, with input.

## Approach

- **One run, one timeline.** A `Playback` resource holds the scripted stage table,
  the carried-over run state (loadout, essence, lifecycle state), and a cursor
  into the current battle's resolved trace. Each battle is resolved instantly by
  the pure rules; playback then reveals its strikes/rounds on a timer.
- **Presentation-only state machine.** Stage intro → battle playback → loot
  reveal → next stage, ending in an epilogue card. All of it lives in
  `prototype/src/`; the core crate is not touched.
- **Reuse the example's numbers.** Same six stages, same drops, same pacing
  constants, same carry-forward rules (body rebuilt per battle; base stability
  stays un-folded so effective stability is recomputed, not compounded). The
  example remains the headless oracle: the window should tell the same story.

## Decisions

Judgment calls made while working unsupervised, with how to reverse each.

1. **Visual port of the scripted run, not a new game mode.** Chosen: the window
   replays exactly the POC's six-stage run. Why: the open question is whether the
   *loop* reads visually; a new mode would add content decisions before the
   presentation is judged. Reverse: once the look is settled, generalize the
   stage table into real encounter generation (the "wave progression" roadmap
   item).

2. **Resolve-then-replay, not ECS-driven combat.** Chosen: battles are resolved
   by the pure functions and the trace is animated on a Bevy timer. Why: the
   core's combat is deliberately pure and testable outside ECS; dragging it into
   the Bevy schedule buys nothing for a presentation spike and risks diverging
   from the tested rules. Reverse: if a future frontend needs live ECS state
   (player movement, pausing mid-combat logic), the thin ECS wrappers in the core
   are the bridge.

3. **Stand-in visuals.** Chosen: colored rectangles for combatants, bar overlays
   for Health and shields, `Text2d` for headers/log/loot. Why: there is no art;
   stand-ins keep the focus on layout, pacing, and readability. Reverse: swap the
   sprite nodes when art or a visual identity exists — the playback data feeding
   them does not change.

4. **Speed control via keyboard: `1`/`2`/`3` set 0.5×/1×/2×, `Space` pauses.**
   Chosen over a clickable UI button. Why: this is the "speed button" the POC
   deferred, and keybinds are the cheapest correct form in Bevy; the pacing
   constants simply multiply by the speed factor. Reverse: a clickable control is
   a small addition once real UI lands; the speed factor is already a resource.

5. **The text example stays.** Chosen: keep `crates/game/examples/gameplay.rs`
   rather than deleting it once the window exists. Why: it is the fast
   verification harness (`--fast` runs the whole story in under a second) and the
   reference for the numbers the window must match. Reverse: delete it only if it
   genuinely rots; it costs nothing to keep.

6. **All code in `prototype/src/`, core untouched.** Chosen: no new core
   capabilities, so the change carries no spec delta (`skip_specs: true`). Why:
   the proposal's out-of-scope list holds; anything that would change core
   behavior belongs in its own change. Reverse: if playback needs a core hook
   (e.g. a pause-aware battle clock), that becomes a spec'd change, not a
   prototype hack.

7. **Drop the scaffolding test rectangle.** Chosen: `setup`'s red test sprite is
   removed; `GamePlugin` is kept only if it is harmless, otherwise the app boots
   with just the prototype's own plugins. Why: the test sprite was a rendering
   smoke test and is noise now. Reverse: trivial either way.

## Risks / follow-ups

- Bevy 0.20 text/input API details (text stack, `Input<KeyCode>`, timers) are
  verified against the actual dependency during implementation, not assumed.
- The window runs on the developer's desktop; verification is "builds clean and
  runs without panicking" plus a human eyeball pass — automated visual assertion
  is out of scope.
- A longer real run would outgrow the scripted stage table; that is the intended
  handoff point to encounter generation.