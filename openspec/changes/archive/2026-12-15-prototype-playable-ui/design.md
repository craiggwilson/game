# Design

## Context

See proposal.md — Why. Current-state facts that shape the approach:

- The core already models everything the UI needs, so nothing below touches
  `crates/game`:
  - `Slot` (components.rs): `Helmet`, `Body`, `Boots`, `Hand` (pairs),
    `Ring` (pairs), `Necklace` — a 1:1 map of the requested doll layout.
  - Equip/move rules (itemization.rs) return typed rejections
    (`EquipRejection::NoSlot`/`SlotFull`, `MoveRejection`) — the drag & drop
    legality source.
  - Per-item aggregation (items.rs): `potency_bonus`, `granted_attacks`,
    `apply_resistance` — the left panel's "equipment contributing to these
    numbers" list.
  - `BattleCombatant`: `attacks: Vec<Attack { damage_type, potency }>`,
    Health, both shields, `Resistances` per type
    (`Resistant(±i32)` / `Immune`); `CharacterStats`: solar/lunar/stability.
  - The enemy name pool is exactly eight names (wave.rs): Husk, Wisp, Snake,
    Brute, Gargoyle, Reaver, Warden, Revenant — the sprite roster.
- The prototype renders a five-panel layout from `Playback` every frame; the
  house rule is that all logic lives in playback. Sprites are `custom_size`
  rectangles; the manage phase is a full-screen banner overlay with keyboard
  lists; the left panel shows bars plus a text inventory section; the bottom
  panel is the always-on battle log.
- Bevy 0.20.1 ships the picking stack behind a feature: `sprite_picking`
  pulls in `bevy_picking` and `bevy_sprite`'s backend, which hit-tests
  sprites by bounding box and emits `PointerClick`/`PointerOver`/`PointerOut`
  observed with `On<...>`; entities opt in with `Pickable`.
- Gates that must hold: `cargo fmt --all -- --check`,
  `cargo clippy --all-targets -- -D warnings`,
  `cargo test --all --all-targets`, the probe (17 waves cleared, fall at 18),
  the text frontend's per-round flow, and the `PROTO_AUTOPLAY` capture run.

## Goals / Non-Goals

**Goals:**

- Simple pixel-art sprites for the player and the eight enemy names, with
  state (fallen, hovered, struck) carried by tints.
- An equipment doll laid out like a human body, raised over the center
  panel, beside an always-live stat panel listing every equipment
  contribution.
- Mouse and drag operability for everything, with legality feedback from the
  core's own equip rules.
- A toggleable battle log; keyboard parity everywhere.

**Non-Goals:**

- No core or spec changes; no real-time agency; no audio; no sprite
  animation; no item icons; no combat RNG or balance work.

## Design Decisions

### Decision 1: committed pixel-art PNGs with a pinned asset root

Sprites live as small PNGs under `prototype/assets/sprites/` — the player,
one per enemy name (16×16, a small shared palette), loaded with
nearest-neighbor filtering so pixels stay crisp when scaled to the stage.
Item and potion sprites join the set (Craig, 2026-12-11): one generic icon
per item archetype (`Physical`, `Magic`, `Artifact`) and a generic potion
bottle — one pixel grid, color-coded per `PotionId` — drawn in the doll
slots, the pack grid, and the belt row. They are generic and repeated;
unique per-item art stays a later decision. The asset root is configured
explicitly in setup so loading never depends on the launch directory. The
files are generated once by a throwaway script (not committed); a short
assets README records the dimensions, the palette, and how to edit the art
afterwards in any pixel editor.

*Alternative considered:* code-generated textures from const pixel grids.
Rejected: editing art inside Rust is miserable, and PNGs are the sustainable
workflow for pixel art.

### Decision 2: sprite tints carry state

`Sprite.color` is the single lever for visual state, composed in a fixed
order so the writers never fight: per-frame owners keep their colors
(`update_foes` owns standing/fallen), then the end-of-chain hover system
brightens the hovered sprite from its base, then the strike flash tints the
struck combatant while playback's flash value is live. Fallen foes keep the
existing dim behavior, now on the sprite texture.

### Decision 3: the doll maps the core `Slot` enum onto the body

A compact 3×3 grid (Craig's tightening, 2026-12-11): the `Necklace` slot
sits left of the head, above the left hand; `Helmet` top-center; the two
`Hand` slots flank `Body` (chest) in the middle row; the two `Ring` slots
sit directly underneath the hands, level with `Boots` (legs) at the
bottom-center. Two-handed items display wherever the core's equip rules
place them; the doll shows loadout contents, it does not re-implement
placement rules.

### Decision 4: one overlay, phase-enabled

The inventory overlay lives over the center panel and is raised by the top
panel's button or the `I` key. It shows the doll, the pack grid, the potion
belt row, and the autobattle toggle. It is interactive during the manage
phase (the moment equipping is legal); outside the manage phase it is
view-only. This replaces the full-screen manage banner — the key-hint line
stays, the left panel's stats stay visible while managing (which is the
point of the always-live panel), and `Tab`/`↑↓`/`U`/`E`/`P`/`A`/`Enter`
keep working with selection mapped onto the doll.

### Decision 5: drag & drop legality comes from the core's rules

Dragging starts on a pack item or a doll slot. On drag start, playback
computes per-slot legality through the itemization helpers (slot match, slot
full, weight) — legal slots get an outline, illegal ones dim. A drop calls
the same playback equip/unequip methods the keyboard calls (new
item/index-based wrappers around `itemization::equip_from_pack` /
`unequip_to_pack`); rejections show their existing reason text. The scene
computes no legality itself.

### Decision 6: the log defaults off; the bottom panel does not reflow

The battle log starts hidden and toggles by button and key. When hidden the
bottom panel is simply not drawn — the design extent stays fixed and the
other panels keep their geometry (no reflow, no layout state). When shown it
occupies the bottom panel exactly as today. Flipping the default is a
one-line change if Craig prefers otherwise.

### Decision 7: everything routes through playback; keyboard parity holds

Every click and drop translates an entity to a playback accessor, and every
accessor is either an existing method or a thin wrapper over existing
state — the scene resolves nothing and holds no timing state (the strike
flash timer lives in playback, decayed with `Res<Time>`). Mouse paths call
the same methods the keys call, so both input paths always log identically;
verification checks the pair and the `PROTO_AUTOPLAY` run (which never moves
the mouse) still clears the same waves.

### Decision 8: polish rides the existing systems

Bar fills ease toward their targets at a fixed real-time rate (a readout,
not a game event) and snap on a views-generation rebuild. Hover is
`PointerOver`/`PointerOut` observers toggling a marker plus the end-of-chain
tint system (decision 2). The strike flash reads playback state. These carry
over from the discarded `prototype-mouse-and-polish` plan unchanged.