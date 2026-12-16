# Proposal

## Why

Phase 4's "UI/UX polish" is the last open box on the roadmap. The prototype
is a stand-in of colored rectangles driven entirely from the keyboard, its
inventory is a text list, and the battle log is permanently on screen.
Craig's direction (2026-12-11): simple pixel-art sprites, an equipment doll
laid out like a human body beside an always-live stat panel, mouse and drag
operability for everything, and a toggleable log. The core already models
everything this needs — the `Slot` enum, equip/move rules with typed
rejections, per-item stat aggregation, resistances, and the eight-name enemy
pool — so this stays a presentation-layer-only change.

## What Changes

- **Pixel-art sprites**: committed PNGs for the player and the eight enemy
  names, drawn simply and scaled with nearest-neighbor filtering. Generic
  item and potion sprites join them — one icon per item archetype and a
  generic potion bottle color-coded per potion type — drawn in the doll
  slots, pack grid, and belt row. Fallen dimming, hover brightening, and
  the strike flash all ride on sprite tints.
- **Always-live left panel**: Health/physical/magical bars plus the
  damage numbers (each attack's type and potency), per-type resistances,
  the energy signature (solar/lunar/stability), and below them every
  equipped item with the numbers it contributes.
- **Equipment doll overlay** over the center panel, raised by a button and a
  keyboard shortcut: a compact 3×3 grid — necklace left of the head above
  the left hand, helmet top-center, hand slots flanking the chest, ring
  slots directly beneath the hands and level with the legs — a 1:1 map of
  the core `Slot` enum. The pack grid and potion belt sit beside it.
- **Mouse and drag for everything**: pause, speed, inventory, and log
  buttons in the top panel; clicking a foe designates it (manual setting);
  clicking a reward card picks it; drag & drop moves items between the pack
  and the doll, highlighting legal slots and dimming illegal ones; drops
  route to the same playback methods the keys call. Between-rounds belt and
  pack quick slots become clickable (drink/queue/fire).
- **Presentation polish**: hover brightening on every clickable, bar fills
  that ease toward their targets instead of snapping, and a brief flash on
  the combatant a strike hit.
- **Toggleable battle log**: off by default, toggled by button and key; when
  shown it is still the bottom panel.
- Keyboard parity holds everywhere — every mouse action has a key, and every
  key keeps working.

## Capabilities

None — the change declares `skip_specs: true`. The prototype is a
presentation layer over the existing rules (precedent:
`2026-12-07-visual-battle-prototype`): no core behavior and no externally
observable game rule changes.

## Impact

- `prototype/Cargo.toml`: bevy `sprite_picking` feature.
- `prototype/assets/` (new): sprite PNGs plus a short README (dimensions,
  palette, how to edit).
- `prototype/src/scene.rs`, `playback.rs`, `input.rs`, `main.rs`: sprite
  rendering, panel redesign, doll overlay, drag & drop, buttons, log toggle,
  polish; playback gains read/action accessors (item contributions,
  per-slot equip legality, index-based equip/unequip, flash state).
- `openspec/brainstorming/game_design.md`: status note refresh.
- No changes to `crates/game`, the text frontend, or any spec.

## Out of Scope

- **No real-time agency** — decisions stay between rounds
  (`combat-agency` D4a; Craig, 2026-12-11).
- **No audio**, no sprite animation (single static frames), no art beyond
  simple pixel stand-ins; a full visual identity stays a later decision.
- **No unique item art** — item and potion sprites are generic and
  repeated; per-item uniqueness stays a later decision.
- **No combat RNG or balance tuning** — the other Phase 4 remainders.