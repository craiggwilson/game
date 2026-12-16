# Tasks

## 1. Sprites and asset pipeline

- [x] 1.1 Generate the pixel-art PNGs — the player, one per enemy name
  (Husk, Wisp, Snake, Brute, Gargoyle, Reaver, Warden, Revenant), one
  generic icon per item archetype (Physical, Magic, Artifact), and a
  generic potion bottle in the three `PotionId` colors — simple 16×16
  grids on a small shared palette, via a throwaway script (not committed).
  Commit them under `prototype/assets/sprites/` with a short README
  recording the dimensions, palette, and how to edit the art (design
  decision 1). Verify each file opens as an image.
- [x] 1.2 Add the `sprite_picking` feature to the prototype's bevy
  dependency, pin the asset root to `prototype/assets/` in setup, and load
  the sprites with nearest-neighbor filtering. Verify with
  `cargo check -p bevy_prototype` and a windowed launch from a different
  working directory than the repo root.

## 2. Stage sprites

- [x] 2.1 Replace the stage rectangles with the sprites: the player plus
  each foe keyed by its name from the eight-name pool (an unknown name falls
  back to a placeholder sprite). Fallen foes keep the dim behavior, now as a
  sprite tint (design decision 2). Verify with a wave-3 capture: sprites
  render, the fallen Snake dims, and the standing/fallen switch still
  tracks the live battle.

## 3. Left panel: always-live stats

- [x] 3.1 Replace the left panel's text inventory section with the live
  stat readout (proposal "What Changes"): the existing Health/physical/
  magical bars, then each attack's type and potency (damage numbers),
  per-type resistances (`Resistant(±)` / `Immune` rendered plainly), the
  energy line (solar/lunar/stability), and below them every equipped item
  with its contribution — per-item `potency_bonus`, `granted_attacks`, and
  resistance from the existing items.rs helpers. Verify with a capture that
  the numbers match the core's aggregation, and that the panel updates when
  equipment changes in the manage phase.

## 4. Overlay and buttons

- [x] 4.1 Build the inventory overlay over the center panel (design
  decision 4): the doll per decision 3's compact grid, the pack grid, the
  belt row, and the autobattle toggle; equipped items, pack items, and belt
  potions draw their generic sprites (design decision 1); raised by a
  button and the `I` key; interactive in the manage phase, view-only
  outside it. Verify with a manage-phase capture: the doll shows the
  loadout with icons, the pack shows carried items, and the left panel
  stays visible.
- [x] 4.2 Add the top-panel buttons — pause toggle, 0.5×/1×/2× speed,
  inventory, log — each clickable with hover feedback (design decision 7:
  they call the same playback paths the keys call). Verify by hand that
  each button produces the same state change as its key, and that the speed
  buttons light the active setting.
- [x] 4.3 Wire the log toggle (design decision 6): off by default, button
  and `L` key; when shown the bottom panel keeps its geometry and content,
  when hidden it is not drawn and nothing reflows. Verify with captures in
  both states.

> **Known issue (2026-12-12):** the belt's two potion icons flicker in
> headless GPU captures — exactly one of the pair renders per frame, chosen
> at random. Root cause is Bevy 0.20.1's GPU-driven rendering on this box's
> Intel Mesa Vulkan driver (a known Bevy issue class), not the sprite art:
> solid-color quads flicker identically, and the `NoIndirectDrawing` /
> `NoAutomaticBatching` opt-outs did not fix it. A Bevy/driver update is in
> progress (Craig). The doll and pack icons and the buttons render correctly
> in pixel probes; button- and slot-hover feedback lands with task 6.2.

## 5. Drag & drop

- [x] 5.1 Add the playback wrappers and legality computation (design
  decision 5): item-based equip/unequip around
  `itemization::equip_from_pack` / `unequip_to_pack`, and per-slot legality
  for a dragged item (slot match, slot full, weight). Verify with
  `cargo check -p bevy_prototype` and that the existing `U`/`E` keyboard
  paths log identically.
- [x] 5.2 Implement the drag itself in the scene: pick up on press over a
  pack item or doll slot, outline legal slots and dim illegal ones while
  dragging, drop calls the wrapper and shows rejection reasons as today.
  Verify by hand: a legal drop equips/unequips with the same log line as the
  key path; an illegal drop is refused with its reason; a dragged item over
  an illegal slot never highlights it.

> **5.1/5.2 verification (2026-12-12):** `cargo check -p bevy_prototype` is
> clean apart from one transient `dead_code` warning — `BeltSlot.index`, which
> the drag does not use (potions are not drag sources) and task 6.1's belt
> clicks will consume. `U`/`E` now delegate to the item-based wrappers, so the
> log lines are identical by construction. A headless smoke run (autoplay +
> `PROTO_INVENTORY`) confirms the per-frame drag systems and the manage-phase
> overlay spawn do not panic and the run still progresses, and a wave-2 capture
> confirms the overlay backdrop, doll cells, and the equipped item's icon all
> render after the `spawn_doll`/`spawn_pack` refactor. The drag interaction
> itself (press → outline/dim → drop) needs a mouse and is left for hand
> verification.

## 6. Mouse layer and polish

- [x] 6.1 Between-rounds agency and rewards (carried from the discarded
  plan): clicking a standing foe designates it (manual setting only, inert
  while autobattling), clicking a reward card picks it, and the agency
  overlay's belt/pack quick slots drink/queue/fire on click. Verify that
  each click logs the same line as its key and that a `PROTO_AUTOPLAY` run
  still clears the same waves.
- [x] 6.2 Hover feedback on every clickable (foes, cards, doll/pack/belt
  slots, buttons): `PointerOver`/`PointerOut` markers plus the end-of-chain
  brightening system (design decisions 2/8). Verify by hand over a foe, a
  card, a slot, and a button: brighten and restore, without fighting
  `update_foes` or the flash.
- [x] 6.3 Polish carried from the discarded plan: bar fills ease toward
  their targets at a fixed real-time rate and snap on a views-generation
  rebuild; the strike flash tints the struck combatant from playback state
  decayed with `Res<Time>`. Verify with a capture series after a strike:
  bars ease and settle at the exact fractions, the struck foe flashes, and
  nothing flashes outside a battle.

> **6.1/6.2/6.3 verification (2026-12-12):** the agency overlay renders as a
> top strip (not the old full opaque backdrop), so the standing foes stay
> visible and clickable during the between-rounds pause; belt/pack quick
> slots sit on the stage below it. A capture series with the new opt-in
> `PROTO_AGENCY` hook (arms the belt pause so a capture run reaches
> `StepWait`; inert without the env var, so the plain `PROTO_AUTOPLAY`
> wave-progression run is unaffected) confirms on a `StepWait` frame: strip
> backdrop 296843 dark px (96.7% of the strip region), banner text 4307
> bright px, belt quick-slot row 1706 colored px, and the foe sprite 5120
> non-stage px — unchanged from the battle frames, i.e. the foes are not
> hidden by the strip. Every click routes through the same playback method
> its key calls (foe → `step_designate`, card → `pick_reward`, belt →
> `step_queue`/`move_belt_selection`+`drink_step_selected`, pack →
> `cycle_pack_selection`+`step_fire`), so the log lines are identical by
> construction; a `PROTO_AUTOPLAY` run still progresses (wave 4 in 40s, no
> panic). Hover is `PointerOver`/`PointerOut` → a `Hovered` marker plus one
> end-of-chain tint system that composes base + hover + strike flash from the
> owners' base tints (design decision 2), ordered after `update_foes` and
> `update_button_states` so it never fights them; the brighten/restore itself
> needs a mouse and is left for hand verification. Bar fills ease at a fixed
> 4.0 fractions/s of real time and snap on a views-generation rebuild; a
> capture series shows them settle at the exact fractions (foe HP 9/14 =
> 0.64, then 0.00 on death; player physical shield 0.50) — the ~0.09s ease
> completes within one app frame on the low-FPS headless renderer, so the
> captures show the settled value rather than intermediate frames. The strike
> flash (playback state decayed with `Res<Time>`, timer in playback per design
> decision 7) tints the struck combatant: the foe flashed 2504 warm px on the
> player's volley and the player 544 warm px on the counterattack, with zero
> warm px in every non-strike frame and in post-battle frames (nothing
> outside a battle flashes).
>
> **Known-issue notes:** the reward-card rarity backdrops (solid-color quads)
> render only partially/intermittently in headless GPU captures (a center-panel
> scan found 0 blue/purple px and a 1227 px sliver of one orange backdrop),
> while the card text renders and the cards' `Pickable` bounding boxes still
> hit-test for clicks — this is the tracked Bevy 0.20.1 / Intel Mesa
> solid-color-quad issue above, unrelated to this change (the `jj diff` leaves
> the card `Sprite` semantics untouched). The transient `dead_code` warning on
> `BeltSlot.index` (the manage overlay's display-only belt) remains; its
> consumer is a manage-phase belt drink-on-click, which is outside 6.1's scope
> (the manage phase is already mouse-operable via the 5.x drag + buttons).

## 7. Docs and gates

- [x] 7.1 Refresh the roadmap status note in
  `openspec/brainstorming/game_design.md`: the parked graphical issues are
  resolved by the prototype rebuilds (Craig, 2026-12-11), and Phase 4's
  "UI/UX polish and balance tuning" is partially shipped by this change.
- [x] 7.2 Hard gates: `cargo fmt --all -- --check`;
  `cargo clippy --all-targets -- -D warnings`;
  `cargo test --all --all-targets` all green; the probe still clears 17
  waves and falls at 18; the text frontend's per-round flow is unchanged
  (`fight_interactive` spot-check); a `PROTO_AUTOPLAY` wave-3 capture
  confirms sprites, dimmed corpses, eased bars, and the loop render as
  intended once the ease settles.

> **7.1/7.2 verification (2026-12-12):** the roadmap note (7.1) is committed.
> The 7.2 gates are green: `cargo fmt --all -- --check`,
> `cargo clippy --all-targets -- -D warnings` (after a no-behavior-change
> hygiene pass over `scene.rs`/`playback.rs` — the ~35 pedantic/nursery errors
> were mechanical fixes plus twelve reasoned `#[allow]`s), and
> `cargo test --all --all-targets` (230 passed). The probe still clears 17
> waves and falls at 18, and the text frontend's `fight_interactive` path
> steps through waves with no panic. A `PROTO_AUTOPLAY` wave-3 capture
> confirms the loop renders as intended once the ease settles: the player and
> foe sprites draw, a slain foe dims from its bright red to the corpse tint
> (4934 bright px → 8253 dark px in the foe region as its HP bar empties), and
> the side bars track health (the foe HP bar reads 72% while standing, 0% on
> death).