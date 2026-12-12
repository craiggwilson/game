# Prototype sprites

Simple pixel-art stand-ins: **16×16 PNGs**, drawn on a small shared palette
and scaled up in-game with nearest-neighbor filtering (crisp pixels, no
smear). One sprite per combatant and a generic icon per item archetype and
potion type — items and potions are deliberately generic and repeated;
unique per-item art is a later decision.

## Files

- `player.png` — the player.
- `husk.png`, `wisp.png`, `snake.png`, `brute.png`, `gargoyle.png`,
  `reaver.png`, `warden.png`, `revenant.png` — one per enemy name the wave
  generator draws from (`crates/game/src/wave.rs`). An unknown name falls
  back to a colored placeholder in the scene.
- `item_physical.png`, `item_magic.png`, `item_artifact.png` — one generic
  icon per `ItemArchetype`, drawn in the doll, the pack, and the loadout.
- `potion_healing.png`, `potion_purifying.png`, `potion_potency.png` — one
  generic bottle shape, color-coded per `PotionId`, drawn in the belt.
- `placeholder.png` — the flat gray fallback for a combatant name without
  dedicated art (defensive: the wave generator only draws from the eight
  named sprites).

## Editing

Any pixel editor works (Aseprite, GIMP, …). Keep the grid at
16×16 and the transparent background; the scene scales whatever it finds.
The palette below is the convention the current art follows — new colors
are fine, but keep them few and distinct.

| char | color | used for |
| --- | --- | --- |
| `g` `G` `d` | (77,162,90) (120,200,130) (45,110,60) | player greens |
| `r` `R` `e` | (192,80,80) (230,120,110) (140,50,50) | enemy reds |
| `w` `W` `k` `K` | (225,228,232) (160,165,172) (90,94,100) (55,58,63) | grays |
| `b` `B` | (228,222,200) (170,164,142) | bone |
| `s` `S` | (170,178,190) (110,118,130) | steel |
| `u` `U` | (95,142,208) (60,95,150) | warden blues |
| `p` `P` | (150,110,200) (105,75,145) | magic purples |
| `y` `Y` | (230,180,80) (170,125,45) | artifact/potency golds |
| `c` `C` | (110,200,210) (70,150,165) | purifying cyans |
| `n` `N` | (140,100,65) (95,65,40) | browns (corks, straps) |
| `l` | (245,248,250) | glass and eye gleams |