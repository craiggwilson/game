// Item sprite library: deterministic 16×16 pixel-art rendering for every
// catalog item. Used by make-item-sprites.html (generator) and
// verify-item-sprites.html (checker). No randomness: every pixel is a pure
// function of the catalog entry (id hash seeds the micro-detail), so the
// generator is re-runnable and stable as the catalog grows.
//
// Style conventions (prototype/assets/README.md): 16×16 grid, transparent
// background, few distinct colors, dark outline derived from the set's dark
// tone, light from the top-left. Slot-family silhouettes keep an item
// readable at a glance; per-set palettes give each set a color identity;
// a seeded micro-detail (keyed by item id) makes every icon unique.
window.ITEM_SPRITES = (function () {
  'use strict';

  const W = 16;
  const H = 16;

  // ---- shared materials (README palette) ---------------------------------

  const GLEAM = '#f5f8fa';
  const STEEL = { l: '#c8ced6', m: '#aab2be', d: '#6e7682' };
  const BROWN = { l: '#8c6441', d: '#5f4128' };
  const GOLD = { l: '#e6b450', d: '#aa7d2d' };

  // ---- per-set color identity ---------------------------------------------
  // l = lit face, m = base, d = shadow, a = accent (gems, glow, sparkle).
  const SET_PALETTES = {
    massiveRift: { l: '#8c96e6', m: '#5a5faf', d: '#32346a', a: '#aae0f0' },
    blightbound: { l: '#aad25f', m: '#6ea03e', d: '#385e2a', a: '#d8ec78' },
    deepSea: { l: '#73c3cd', m: '#3e7d9b', d: '#203e5f', a: '#a0e6eb' },
    petrificant: { l: '#b2aca0', m: '#7a746a', d: '#46423c', a: '#cdc8be' },
    cinderfallPact: { l: '#f2a555', m: '#c85c30', d: '#702a1e', a: '#ffd26e' },
    moonveilWards: { l: '#cdd2ee', m: '#848ac0', d: '#484a76', a: '#ecf0ff' },
    stillwaterVigil: { l: '#8ecac4', m: '#569896', d: '#2e5c60', a: '#beebe6' },
    venomsoakRegalia: { l: '#c08ed4', m: '#8456a2', d: '#482e60', a: '#e2b4f0' },
    emberguardAegis: { l: '#ebb65c', m: '#b67a34', d: '#603c1e', a: '#ffdc8c' },
    era6Relics: { l: '#e8dec0', m: '#aca080', d: '#605a44', a: '#f6f0d8' },
    singularity: { l: '#9870ca', m: '#6a4c92', d: '#382852', a: '#96e1f5' },
    riftheart: { l: '#e87a8e', m: '#a23e6e', d: '#52203e', a: '#ffaabe' },
  };

  // ---- color helpers -------------------------------------------------------

  function hexToRgb(hex) {
    const n = parseInt(hex.slice(1), 16);
    return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
  }

  function rgbToHex(rgb) {
    return '#' + rgb.map((v) => Math.round(Math.max(0, Math.min(255, v)))
      .toString(16).padStart(2, '0')).join('');
  }

  // Outline = the set's dark tone scaled down (matches how the existing
  // combatant sprites darken their fill for the outline).
  function outlineOf(darkHex) {
    return rgbToHex(hexToRgb(darkHex).map((v) => v * 0.55));
  }

  function paletteFor(setId) {
    const base = SET_PALETTES[setId] || SET_PALETTES.singularity;
    return { l: base.l, m: base.m, d: base.d, a: base.a, outline: outlineOf(base.d) };
  }

  // Every color the generator may emit — the verifier checks pixels against
  // this declared set (plus the exact-match tolerance).
  function declaredColors() {
    const out = [GLEAM];
    for (const mat of [STEEL, BROWN, GOLD]) out.push(mat.l, mat.d);
    out.push(STEEL.m);
    for (const id of Object.keys(SET_PALETTES)) {
      const p = paletteFor(id);
      out.push(p.l, p.m, p.d, p.a, p.outline);
    }
    return out;
  }

  // ---- seeded detail -------------------------------------------------------
  // FNV-1a over the item id, then mulberry32: deterministic per-id detail
  // picks so two items sharing a set+form still differ structurally.

  function hashSeed(str) {
    let h = 2166136261 >>> 0;
    for (let i = 0; i < str.length; i += 1) {
      h ^= str.charCodeAt(i);
      h = Math.imul(h, 16777619) >>> 0;
    }
    return h >>> 0;
  }

  function mulberry32(seed) {
    let a = seed >>> 0;
    return function () {
      a = (a + 0x6d2b79f5) >>> 0;
      let t = a;
      t = Math.imul(t ^ (t >>> 15), t | 1);
      t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
  }

  // ---- grid ----------------------------------------------------------------
  // A grid is 256 cells; each cell is null (transparent) or a color string.
  // Sentinel strings mark silhouette pixels for the shading pass.

  const SENT_MAIN = '\u0001M';
  const SENT_STEEL = '\u0001S';
  // Marks pixels that must stay transparent (ring finger holes); the outline
  // pass skips them and they are cleared back to null at the end of shading.
  const SENT_HOLE = '\u0001H';

  function newGrid() {
    return { cells: new Array(W * H).fill(null) };
  }

  function px(g, x, y, c) {
    if (x >= 0 && x < W && y >= 0 && y < H) g.cells[y * W + x] = c;
  }

  function rect(g, x, y, w, h, c) {
    for (let j = y; j < y + h; j += 1) for (let i = x; i < x + w; i += 1) px(g, i, j, c);
  }

  function hline(g, x0, x1, y, c) {
    for (let x = x0; x <= x1; x += 1) px(g, x, y, c);
  }

  function vline(g, x, y0, y1, c) {
    for (let y = y0; y <= y1; y += 1) px(g, x, y, c);
  }

  // Circle centered at (cx, cy) in pixel-index space (half-integer centers
  // like 7.5 keep shapes symmetric on the 16-grid).
  function circle(g, cx, cy, r, c) {
    const r2 = r * r;
    const x0 = Math.floor(cx - r); const x1 = Math.ceil(cx + r);
    const y0 = Math.floor(cy - r); const y1 = Math.ceil(cy + r);
    for (let y = y0; y <= y1; y += 1) {
      for (let x = x0; x <= x1; x += 1) {
        const dx = x - cx; const dy = y - cy;
        if (dx * dx + dy * dy <= r2) px(g, x, y, c);
      }
    }
  }

  // ---- shading + outline passes --------------------------------------------
  // Sentinel pixels become the material's l/m/d from top-left exposure:
  // up- or left-exposed pixels catch the light, down/right-exposed go dark.
  // Then every transparent pixel 4-adjacent to art gets the dark outline.

  function shadeAndOutline(g, pal) {
    const cells = g.cells;
    const snap = cells.slice();
    for (let y = 0; y < H; y += 1) {
      for (let x = 0; x < W; x += 1) {
        const i = y * W + x;
        const v = snap[i];
        if (v !== SENT_MAIN && v !== SENT_STEEL) continue;
        const mat = v === SENT_MAIN ? pal : STEEL;
        const up = y === 0 || snap[i - W] === null;
        const left = x === 0 || snap[i - 1] === null;
        const down = y === H - 1 || snap[i + W] === null;
        const right = x === W - 1 || snap[i + 1] === null;
        let col;
        if (up || left) col = mat.l;
        else if (down || right) col = mat.d;
        else col = mat.m;
        cells[i] = col;
      }
    }
    const snap2 = cells.slice();
    const isArt = (s) => s !== null && s !== SENT_HOLE;
    for (let y = 0; y < H; y += 1) {
      for (let x = 0; x < W; x += 1) {
        const i = y * W + x;
        if (cells[i] !== null) continue;
        const near = (y > 0 && isArt(snap2[i - W]))
          || (y < H - 1 && isArt(snap2[i + W]))
          || (x > 0 && isArt(snap2[i - 1]))
          || (x < W - 1 && isArt(snap2[i + 1]));
        if (near) cells[i] = pal.outline;
      }
    }
    // Clear hole markers back to transparent.
    for (let i = 0; i < cells.length; i += 1) {
      if (cells[i] === SENT_HOLE) cells[i] = null;
    }
  }

  // Rarity accent: uncommon gets one gleam pixel on the item's gem/core;
  // rare gets the gleam plus one accent pixel. Common stays matte.
  function sparkle(g, x, y, pal, rarity) {
    if (rarity === 'common') return;
    const i = y * W + x;
    if (g.cells[i] === null) return;
    g.cells[i] = GLEAM;
    if (rarity === 'rare') px(g, x + 1, y, pal.a);
  }

  return {
    W, H, GLEAM, STEEL, BROWN, GOLD, SET_PALETTES,
    SENT_MAIN, SENT_STEEL, SENT_HOLE,
    hashSeed, mulberry32, paletteFor, declaredColors, outlineOf,
    newGrid, px, rect, hline, vline, circle, shadeAndOutline, sparkle,
  };
})();