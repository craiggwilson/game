// Shared pixel checks for item sprites: used by the generator page
// (self-check before emitting) and the verifier page (checks the PNGs on
// disk). Every icon is a { id, data } pair where data is a 16×16 RGBA
// Uint8ClampedArray (64 bytes × 16).
window.SPRITE_CHECKS = (function () {
  'use strict';

  const L = window.ITEM_SPRITES;

  // Tuned bands (see REPORT in make-item-sprites.html):
  const MIN_OPAQUE = 60;   // icons must read as substantial shapes
  const MAX_OPAQUE = 220;  // icons must keep transparent margin/breathing room
  const MAX_COLORS = 10;   // README: few and distinct
  const COLOR_TOLERANCE = 12; // per-channel distance to a declared color
  const MIN_PAIR_DIFF = 40;   // pixels that must differ between any two icons

  function rgbaToHex(r, g, b) {
    return '#' + [r, g, b].map((v) => v.toString(16).padStart(2, '0')).join('');
  }

  function hexToRgb(hex) {
    const n = parseInt(hex.slice(1), 16);
    return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
  }

  function colorDistSq(a, b) {
    const dr = a[0] - b[0]; const dg = a[1] - b[1]; const db = a[2] - b[2];
    return dr * dr + dg * dg + db * db;
  }

  function analyze(data) {
    let opaque = 0;
    let semiAlpha = 0;
    const colors = new Map(); // hex -> count
    for (let i = 0; i < data.length; i += 4) {
      const a = data[i + 3];
      if (a === 0) continue;
      if (a !== 255) semiAlpha += 1;
      opaque += 1;
      const hex = rgbaToHex(data[i], data[i + 1], data[i + 2]);
      colors.set(hex, (colors.get(hex) || 0) + 1);
    }
    return { opaque, semiAlpha, colors };
  }

  // icons: [{ id, data }] — returns { lines, pass, fail, stats }.
  function checkIcons(icons) {
    const lines = [];
    let pass = 0;
    let fail = 0;
    const declared = L.declaredColors().map(hexToRgb);
    const tolSq = COLOR_TOLERANCE * COLOR_TOLERANCE * 3;
    const stats = { minOpaque: Infinity, maxOpaque: 0, maxColors: 0, minPairDiff: Infinity, minPair: null, maxColorDev: 0 };

    const check = (name, ok, detail) => {
      if (ok) { pass += 1; lines.push('PASS ' + name); } else { fail += 1; lines.push('FAIL ' + name + (detail ? ' — ' + detail : '')); }
    };

    // Per-icon checks.
    for (const icon of icons) {
      const a = analyze(icon.data);
      stats.minOpaque = Math.min(stats.minOpaque, a.opaque);
      stats.maxOpaque = Math.max(stats.maxOpaque, a.opaque);
      stats.maxColors = Math.max(stats.maxColors, a.colors.size);
      let offPalette = 0;
      let maxDev = 0;
      for (const hex of a.colors.keys()) {
        const rgb = hexToRgb(hex);
        let best = Infinity;
        for (const d of declared) best = Math.min(best, colorDistSq(rgb, d));
        if (best > tolSq) offPalette += 1;
        maxDev = Math.max(maxDev, Math.sqrt(best));
      }
      stats.maxColorDev = Math.max(stats.maxColorDev, maxDev);
      check('icon ' + icon.id + ' opaque in [' + MIN_OPAQUE + ',' + MAX_OPAQUE + ']',
        a.opaque >= MIN_OPAQUE && a.opaque <= MAX_OPAQUE, 'got ' + a.opaque);
      check('icon ' + icon.id + ' fully opaque or clear', a.semiAlpha === 0, 'semi-transparent pixels: ' + a.semiAlpha);
      check('icon ' + icon.id + ' colors ≤ ' + MAX_COLORS, a.colors.size <= MAX_COLORS, 'got ' + a.colors.size);
      check('icon ' + icon.id + ' colors on declared palette', offPalette === 0, offPalette + ' off-palette colors, max dev ' + maxDev.toFixed(1));
    }

    // Pairwise distinctness.
    let minPairDiff = Infinity;
    let minPair = null;
    for (let i = 0; i < icons.length; i += 1) {
      for (let j = i + 1; j < icons.length; j += 1) {
        const A = icons[i].data; const B = icons[j].data;
        let diff = 0;
        for (let k = 0; k < A.length; k += 1) if (A[k] !== B[k]) diff += 1;
        if (diff < minPairDiff) { minPairDiff = diff; minPair = icons[i].id + ' vs ' + icons[j].id; }
      }
    }
    stats.minPairDiff = minPairDiff;
    stats.minPair = minPair;
    check('all pairs differ by ≥ ' + MIN_PAIR_DIFF + ' pixels', minPairDiff >= MIN_PAIR_DIFF,
      'closest pair: ' + minPair + ' at ' + minPairDiff + ' pixels');

    lines.push('SUMMARY opaque=[' + stats.minOpaque + '..' + stats.maxOpaque + '] maxColors=' + stats.maxColors +
      ' minPairDiff=' + minPairDiff + ' (' + minPair + ') maxColorDev=' + stats.maxColorDev.toFixed(1));
    return { lines, pass, fail, stats };
  }

  return { checkIcons, analyze, MIN_OPAQUE, MAX_OPAQUE, MAX_COLORS, COLOR_TOLERANCE, MIN_PAIR_DIFF };
})();