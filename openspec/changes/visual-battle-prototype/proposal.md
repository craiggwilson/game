## Why

The text POC (`crates/game/examples/gameplay.rs`, archived change
`2026-12-07-gameplay-poc`) proved the core loop is watchable and legible. The next
item on the roadmap (Phase 2: "Basic 2D rendering and input handling") is to see
that same loop in a window, with input — which finally delivers the mid-run speed
control the POC deferred to a start-time flag. This validates the
core/presentation split from a real frontend before any art or UI investment.

## What Changes

- Builds out the `prototype` crate (Bevy 0.20.1) into a **visual port of the
  scripted POC run**: the same six encounters and the same scripted item drops,
  each battle resolved by the real `battle::resolve_battle` and replayed on screen
  with paced timing.
- Stand-in visuals only: colored rectangles for player and enemies, Health/Shield
  bars, and text for stage headers, battle log lines, and loot reveals. No art —
  none exists yet.
- Keyboard input: a playback speed control (the "speed button") and pause/resume.
- The headless text example stays as the fast, CI-friendly reference harness.

## Out of Scope

- **No art or final visuals.** Rectangles and bars are stand-ins; a visual
  identity is a later decision.
- **No core crate changes.** The prototype consumes the existing rules; combat,
  itemization, and balance behavior are untouched, so there is no spec delta.
- **No real loot selection or inventory UI.** Drops remain scripted and
  auto-equipped, exactly as in the text POC.
- **No encounter generation / wave progression.** The stage table stays scripted;
  spawning and waves are a separate future change.
- **No persistence, audio, or window customization.**
- **No ECS-driven battle simulation.** Battles are resolved instantly by the pure
  rules and the trace is animated, mirroring the text POC's "replay, don't stream"
  approach; wiring combat into Bevy ECS is not required to judge the loop.