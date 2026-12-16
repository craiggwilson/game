# HTML Prototype

A self-contained HTML/JavaScript prototype of the run loop — a presentation
layer sibling of the Bevy prototype (`prototype/`). The game rules run on the
**real Rust core, compiled to WebAssembly** (`crates/game-wasm`); a faithful
JavaScript port of the same rules ships as a graceful fallback. No build step
to *run* the app, no dependencies, no server — it opens from `file://`.

## Open it

Open `index.html` in a browser (double-click, or `file://` directly — classic
scripts only, works offline):

```
chromium prototype-html/index.html
```

Mouse-only by design: **zero keyboard handlers**. Drag & drop (Pointer
Events, with a click-select → click-target fallback for touch), click an
enemy (canvas or bestiary card) to designate, click potions to drink, buttons
for everything else.

## Engine selection

Boot prefers, in order (see `pickCreateGame` in `src/ui.js`):

1. **WASM bridge** (`src/engine-wasm.js` over `src/engine-wasm-data.js`) —
   the real Rust core (`crates/game` via `crates/game-wasm`). The `.wasm`
   bytes ride as base64 inside `engine-wasm-data.js` so the page works from
   `file://` with no fetch/server.
2. **JS engine port** (`src/engine.*.js`) — the fallback if wasm fails to
   load or initialize (a `console.warn` marks the fallback).
3. **Scripted mock** (`src/mock.js`) — also forced by `#engine=mock` (the
   headless-shot hook).

Both engines implement the same contract (`CONTRACT.md`), so the UI is
identical on either.

### Rebuilding the wasm bridge

After any change under `crates/`, regenerate the embedded module:

```
nix develop --command ./prototype-html/build-wasm.sh
```

It builds `crates/game-wasm` for `wasm32-unknown-unknown` (release), runs
`wasm-bindgen` (version-pinned to match nixpkgs' CLI), transforms the glue to
a classic script, and base64-embeds the binary. The compiled core is ~0.31 MiB.

## What's here

| Path | What |
| --- | --- |
| `index.html` | the page; loads engines → mock → ui, boots with wasm preference |
| `crates/game-wasm/` (repo root) | the Rust → wasm bridge: contract API over the core, run glue ported from `prototype/src/run.rs` |
| `build-wasm.sh` | the rebuild script above (run from the repo root) |
| `src/engine-wasm.js`, `src/engine-wasm-data.js` | wasm loader/adapter + embedded base64 module |
| `src/engine.rng.js` … `src/engine.game.js` | the JS rules port (fallback engine) |
| `src/ui.js`, `src/ui-scene.js`, `src/style.css` | HUD, doll/pack/belt panels (left), bestiary panel (right), drag & drop, tooltips, reward cards, log; canvas battle scene |
| `src/mock.js` | scripted engine with the same API (3-wave demo loop) |
| `test/engine.test.html` | 36 fidelity gates for the JS port (headless) |
| `test/wasm.test.html` | 18 checks for the wasm bridge (headless) |
| `test/ui-feed.test.html` | 10 scene event-normalization checks (headless) |
| `assets/sprites/` | the Bevy prototype's 16×16 pixel sprites, reused |
| `CONTRACT.md` | the engine ↔ UI contract every engine implements |

## Fidelity

Three independent gates, all headless (`chromium --headless=new --no-sandbox
--disable-gpu --disable-dev-shm-usage --dump-dom file://…`):

- **`test/wasm.test.html` (18/18)** — the wasm bridge boots from `file://`,
  its snapshot matches the contract (including `chances`, `wavePreview`,
  `wavePreviewFor`), it is deterministic (byte-identical replays), and its
  wave-1 fight is **deep-equal to the JS engine's** — which is itself gated
  against the Rust probe, so parity transmits.
- **`test/engine.test.html` (36/36)** — the JS port's gates: splitmix64 /
  wave / offer goldens extracted from the Rust, damage chains, determinism,
  and the committed arc (seed 85 clears 15 / falls at 16, matching
  `cargo run -p game --example gameplay -- --fast` pick-for-pick).
- **The Rust probe itself** — the wasm cross-check caught a real wasm32 bug
  in the core (`rng::below` collapsed draws ≥ 2³² to 0 where `usize` is
  u32, making every positive chance roll fire). Fixed by taking the modulo
  in `u64`; native behavior is bit-identical and the committed arc was
  re-verified (15 cleared / fall at 16) after the fix.

The wasm bridge runs the core's own rules, so on that path fidelity is
structural, not transcribed.

## Layout

- **Left**: loadout doll (drag & drop), pack, potion belt, innates.
- **Center**: canvas battle scene (sprites, animations, particles), wave
  banners, reward cards, run-end overlay, phase action bar.
- **Right**: bestiary — live enemy cards during battle (health, shields,
  attacks, resistances, essence, click-to-designate); the incoming wave's
  deterministic roster between waves (`wavePreview`).

## Out of scope (deliberately)

Sanctum / meta progression (shards, unlocks, save files), audio, keyboard
input. The Bevy prototype ships none of the meta layer either
(`run.rs`: meta integration is a later change), so this matches it. The WASM
bridge is additive — the Bevy prototype keeps working unchanged, so nothing
precludes returning to Bevy as the primary visual layer.