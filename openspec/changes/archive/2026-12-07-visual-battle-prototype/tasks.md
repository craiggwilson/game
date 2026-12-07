# Tasks

## 1. Visual playback (prototype crate)

- [x] 1.1 Replace the scaffolding `main.rs` with a small module layout (app,
  playback state, input, rendering) that boots a Bevy 0.20.1 window with a 2D
  camera.
- [x] 1.2 Port the scripted run: stage table, scripted drops, and carry-forward
  run state, resolving each battle with `battle::resolve_battle` and replaying
  its trace on a paced timer (same constants as the text example).
- [x] 1.3 Render the scene: stand-in rectangles for player and enemies,
  Health/Shield bars that update as strikes land, text for stage header, battle
  log lines, loot reveal, and epilogue.
- [x] 1.4 Add keyboard input: `1`/`2`/`3` set 0.5×/1×/2× playback speed, `Space`
  toggles pause/resume.
- [x] 1.5 Keep it clippy-clean under the workspace lints (small functions, no
  unwrap/expect/panic/indexing) and `cargo fmt` clean; core crate untouched.

## 2. Verification

- [x] 2.1 `cargo run -p prototype` opens a window and plays the full six-stage
  run without panicking; the speed and pause keys work.
- [x] 2.2 The window's story matches the text example: same growth (strike power
  13 → 14 → 16 → 18), same loot, same victory over the finale.
- [x] 2.3 `cargo test` still passes (91), `cargo clippy --all --all-targets -D
  warnings` clean, `cargo fmt --all -- --check` clean.

## 3. Grounding

- [x] 3.1 Proposal, design (with the decision log), and tasks recorded under this
  change; `skip_specs` set, since the prototype changes no core behavior.