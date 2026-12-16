# HTML Prototype

A self-contained HTML/JavaScript prototype of the run loop — a presentation
layer sibling of the Bevy prototype (`prototype/`), not a replacement for the
Rust core. The rules are **ported to JavaScript** (not compiled to WASM): no
build step, no dependencies, no server.

## Open it

Open `index.html` in a browser (double-click, or `file://` directly — classic
scripts only, works offline):

```
chromium prototype-html/index.html
```

Mouse-only by design: **zero keyboard handlers**. Drag & drop (Pointer
Events, with a click-select → click-target fallback for touch), click an
enemy to designate, click potions to drink, buttons for everything else.

## What's here

| Path | What |
| --- | --- |
| `index.html` | the page; loads engine → mock → ui, boots the game |
| `src/engine.rng.js` | splitmix64 (BigInt), seeded offer/battle streams |
| `src/engine.data.js` | balance constants, 48-item catalog, sets, potions, innates, wave table, offer generation |
| `src/engine.combat.js` | the battle round/step machine, damage math, statuses, lifecycle |
| `src/engine.game.js` | run state machine: phases, actions, apply_choice, attrition |
| `src/ui.js`, `src/ui-scene.js`, `src/style.css` | HUD, doll/pack/belt panels, drag & drop, tooltips, reward cards, log; canvas battle scene (sprites, animations, particles) |
| `src/mock.js` | scripted engine with the same API (3-wave demo loop) — the UI runs standalone against it |
| `test/engine.test.html` | 36 fidelity gates (headless) |
| `test/ui-feed.test.html` | 10 scene event-normalization checks (headless) |
| `assets/sprites/` | the Bevy prototype's 16×16 pixel sprites, reused |
| `CONTRACT.md` | the engine ↔ UI contract both lanes built against |

The engine is a faithful port of `crates/game` + `prototype/src/run.rs` +
`playback.rs`. Fidelity is gated, not assumed: `test/engine.test.html` pins
splitmix64 goldens, wave generation (waves 1–20), the offer stream (waves
1–10), hand-computed damage chains, determinism, and the **committed arc** —
seed 85 (`0x55`) clears 15 waves and falls at 16, matching the Rust
`--example gameplay -- --fast` reference pick-for-pick. Re-run both pages:

```
chromium --headless=new --no-sandbox --disable-gpu --disable-dev-shm-usage \
  --dump-dom file://$PWD/prototype-html/test/engine.test.html
chromium --headless=new --no-sandbox --disable-gpu --disable-dev-shm-usage \
  --dump-dom file://$PWD/prototype-html/test/ui-feed.test.html
```

Headless screenshot hooks (used for verification): `#phase=manage|battle|
reward|runEnd`, `&steps=N` (leave battle mid-fight), `&engine=mock` (force
the mock), `&freeze=1` (halt pacing for deterministic shots).

## Out of scope (deliberately)

Sanctum / meta progression (shards, unlocks, save files), audio, WASM of the
Rust core, keyboard input. The Bevy prototype ships none of the meta layer
either (`run.rs`: meta integration is a later change), so this matches it.

If this frontend graduates from prototype to a real presentation layer, the
fidelity-preserving route is WASM of the Rust core: the ten rules modules
are already bevy-free apart from one `#[derive(Component)]` in `battle.rs`,
so a `wasm32` target + a thin `wasm-bindgen` state bridge would replace
`src/engine.*.js` behind the same API the UI consumes.

## Known deviations from CONTRACT.md

- `strikePreview` is 13 on a fresh run (the contract's 10 was illustrative;
  the engine is faithful to `run.rs`, which folds the capped energy factor).
- Weight capacity is 16 (`10 + base/10`, per `run.rs`), not the contract's
  illustrative 10.
- The catalog is the full 48 items (the contract's "42" undercounts the
  Rust pool).
- The mock's battle events use a legacy nested shape (`{kind, …payload}`);
  `ui-scene.js` `feed()` normalizes both it and the engine's contract shape
  (`{type, …payload}`), checked by `test/ui-feed.test.html`.