// Item sprite forms: one silhouette per slot family (helmet, body plate,
// boots, hand items, ring, necklace, carried trinket), with seeded
// micro-detail keyed by item id so every icon is unique but family-cohesive.
// Depends on window.ITEM_SPRITES (item-sprite-lib.js).
window.ITEM_FORMS = (function () {
  'use strict';

  const L = window.ITEM_SPRITES;
  const { SENT_MAIN: M, SENT_STEEL: S, px, rect, hline, vline, circle, sparkle } = L;

  // ---- form resolver --------------------------------------------------------
  // Explicit forms for items whose silhouette is defined by their identity,
  // keyword fallbacks for the rest, slot fallback last. New catalog entries
  // get a sensible silhouette without touching this file.

  const FORM_BY_ID = {
    'iron-sword': 'broadsword',
    'thunder-maul': 'maul',
    'chaos-orb': 'orb',
    'riftheart': 'orb',
    'sunforge-brand': 'brand',
    'venom-vial': 'vial',
    'regal-venom': 'vial',
    'wispwind-cloak': 'cloak',
  };

  const KEYWORDS = [
    [/broadsword|two.?hand/i, 'broadsword'],
    [/maul|hammer/i, 'maul'],
    [/orb/i, 'orb'],
    [/focus/i, 'focus'],
    [/vial|venom/i, 'vial'],
    [/buckler|shield|aegis/i, 'shield'],
    [/brand/i, 'brand'],
    [/sword|edge|blade/i, 'blade'],
    [/cloak/i, 'cloak'],
    [/boot/i, 'boots'],
  ];

  function formFor(def) {
    if (FORM_BY_ID[def.id]) return FORM_BY_ID[def.id];
    // Slot decides the family first; keywords only pick within a family
    // (hand-item shape, cloak vs plate) so a name like "Venomsoak Band"
    // can't hijack a ring into the vial form.
    switch (def.slot) {
      case 'ring': return 'ring';
      case 'necklace': return 'necklace';
      case 'helmet': return 'helmet';
      case 'boots': return 'boots';
      case 'body':
        for (const [re, form] of KEYWORDS) if (re.test(def.name)) return form;
        return 'plate';
      case 'hand':
        for (const [re, form] of KEYWORDS) if (re.test(def.name)) return form;
        return def.archetype === 'physical' ? 'blade'
          : def.archetype === 'artifact' ? 'orb' : 'focus';
      default: return 'charm';
    }
  }

  // Pendant variant for necklaces (stone by default).
  function pendantFor(def) {
    if (/locket/i.test(def.name)) return 'locket';
    if (/coin/i.test(def.name)) return 'coin';
    return 'stone';
  }

  // Per-item flags that override seeded detail.
  function flagsFor(def, form) {
    const f = new Set();
    if (def.id === 'riftheart') f.add('heart');
    if (def.id === 'era-6-elixir') f.add('vialGem');
    if (def.id === 'regal-venom') f.add('regal');
    if (def.id === 'thornbed-buckler') f.add('thorns');
    if (form === 'orb' && def.archetype === 'magic') f.add('gleamStrong');
    return f;
  }

  // ---- forms ----------------------------------------------------------------
  // Each form paints the silhouette with sentinels (M = set material,
  // S = steel) and final colors for details; the lib then shades + outlines.

  const FORMS = {};

  FORMS.blade = function (g, c) {
    // Vertical sword: pointed 3-wide steel blade, set-colored guard/pommel.
    px(g, 7, 1, M); // tip
    rect(g, 6, 2, 3, 8, M); // blade y2..9
    hline(g, 4, 11, 10, M); // guard
    vline(g, 7, 11, 12, L.BROWN.l); // grip
    hline(g, 6, 8, 13, M); // pommel
    const seed = c.seed;
    // Seeded: guard gem position, blade nick, pommel width.
    const gemX = [5, 7, 9][seed % 3];
    px(g, gemX, 10, c.pal.a);
    if ((seed >> 2) % 2 === 1) px(g, 6, 3 + ((seed >> 4) % 5), null); // nick
    if ((seed >> 6) % 2 === 1) { px(g, 5, 13, M); px(g, 9, 13, M); }
    sparkle(g, gemX, 10, c.pal, c.rarity);
  };

  FORMS.broadsword = function (g, c) {
    // Two-handed: broad steel blade, wide guard, heavier grip.
    hline(g, 6, 9, 1, M); // tip row
    rect(g, 5, 2, 6, 8, M); // blade y2..9
    rect(g, 2, 10, 12, 2, M); // guard y10..11
    vline(g, 7, 12, 13, L.BROWN.l); // grip
    vline(g, 8, 12, 13, L.BROWN.l);
    hline(g, 6, 9, 14, M); // pommel
    const seed = c.seed;
    const fuller = seed % 3;
    if (fuller === 0) { vline(g, 7, 3, 8, c.pal.d); vline(g, 8, 3, 8, c.pal.d); }
    else if (fuller === 1) { px(g, 6, 4, c.pal.d); px(g, 9, 7, c.pal.d); }
    // Seeded guard rivets.
    if ((seed >> 2) % 2 === 1) { px(g, 3, 10, c.pal.a); px(g, 12, 11, c.pal.a); }
    sparkle(g, 7, 10, c.pal, c.rarity);
  };

  FORMS.maul = function (g, c) {
    // War maul: wide steel head on a brown haft.
    rect(g, 3, 2, 10, 5, S); // head y2..6
    vline(g, 7, 7, 14, L.BROWN.l); // haft
    vline(g, 8, 7, 14, L.BROWN.l);
    hline(g, 6, 9, 14, L.BROWN.d); // butt cap
    const seed = c.seed;
    const bands = 1 + (seed % 2);
    if (bands >= 1) vline(g, 5, 2, 6, L.STEEL.d);
    if (bands >= 2) vline(g, 10, 2, 6, L.STEEL.d);
    if ((seed >> 2) % 2 === 1) { px(g, 7, 3, c.pal.a); px(g, 8, 4, c.pal.a); px(g, 7, 5, c.pal.a); } // bolt mark
    sparkle(g, 4, 3, c.pal, c.rarity);
  };

  FORMS.orb = function (g, c) {
    // Crystal orb: set-colored sphere with a seeded core and a top-left gleam.
    circle(g, 7.5, 7.5, 5.6, M);
    px(g, 4, 4, L.GLEAM); // fixed sphere gleam (top-left light)
    const seed = c.seed;
    const core = seed % 4;
    if (c.flags.has('heart')) {
      // Riftheart: a small heart core.
      px(g, 6, 6, c.pal.a); px(g, 8, 6, c.pal.a);
      rect(g, 5, 7, 5, 2, c.pal.a);
      hline(g, 6, 8, 9, c.pal.a);
      px(g, 7, 10, c.pal.a);
      sparkle(g, 7, 7, c.pal, c.rarity);
    } else if (core === 0) {
      rect(g, 6, 6, 3, 3, c.pal.a);
      sparkle(g, 7, 7, c.pal, c.rarity);
    } else if (core === 1) {
      px(g, 7, 5, c.pal.a); px(g, 6, 6, c.pal.a); px(g, 7, 6, c.pal.a);
      px(g, 8, 6, c.pal.a); px(g, 7, 7, c.pal.a); px(g, 7, 8, c.pal.a);
      px(g, 6, 9, c.pal.a); px(g, 8, 9, c.pal.a);
      sparkle(g, 7, 6, c.pal, c.rarity);
    } else if (core === 2) {
      rect(g, 7, 7, 2, 2, c.pal.a);
      px(g, 5, 5, c.pal.l); px(g, 10, 9, c.pal.d);
      sparkle(g, 7, 7, c.pal, c.rarity);
    } else {
      rect(g, 6, 7, 4, 2, c.pal.a);
      sparkle(g, 7, 7, c.pal, c.rarity);
    }
  };

  FORMS.focus = function (g, c) {
    // Staff focus: pronged head around a floating gem, brown rod.
    const seed = c.seed;
    const prongs = seed % 3;
    if (prongs === 0) {
      vline(g, 4, 3, 7, M); vline(g, 11, 3, 7, M); hline(g, 4, 11, 8, M);
    } else if (prongs === 1) {
      px(g, 4, 5, M); px(g, 4, 6, M); px(g, 5, 7, M); px(g, 6, 8, M);
      px(g, 9, 8, M); px(g, 10, 7, M); px(g, 11, 6, M); px(g, 11, 5, M);
    } else {
      vline(g, 5, 2, 6, M); vline(g, 10, 2, 6, M); hline(g, 5, 10, 7, M);
    }
    const gem = (seed >> 3) % 3;
    if (gem === 0) { rect(g, 7, 5, 2, 2, c.pal.a); sparkle(g, 7, 5, c.pal, c.rarity); }
    else if (gem === 1) {
      px(g, 7, 4, c.pal.a); px(g, 6, 5, c.pal.a); px(g, 7, 5, c.pal.a);
      px(g, 8, 5, c.pal.a); px(g, 7, 6, c.pal.a);
      sparkle(g, 7, 5, c.pal, c.rarity);
    } else {
      rect(g, 6, 5, 3, 3, c.pal.a); px(g, 6, 5, null); px(g, 8, 5, null);
      sparkle(g, 7, 6, c.pal, c.rarity);
    }
    vline(g, 7, 9, 14, L.BROWN.l); // rod
    vline(g, 8, 9, 14, L.BROWN.d);
    const wrapY = 10 + ((seed >> 5) % 3);
    px(g, 7, wrapY, c.pal.a); px(g, 8, wrapY, c.pal.a);
    if ((seed >> 7) % 2 === 1) hline(g, 6, 8, 14, c.pal.m); // knob
  };

  FORMS.brand = function (g, c) {
    // Branding iron: solid stamp head with a heated lower edge, rod handle.
    rect(g, 4, 1, 8, 6, M); // slab y1..6
    hline(g, 4, 11, 7, c.pal.a); // heated edge
    const seed = c.seed;
    const mark = seed % 3;
    if (mark === 0) { px(g, 7, 3, c.pal.d); px(g, 8, 3, c.pal.d); px(g, 7, 4, c.pal.d); px(g, 8, 4, c.pal.d); }
    else if (mark === 1) { hline(g, 6, 9, 4, c.pal.d); }
    else { vline(g, 7, 2, 5, c.pal.d); }
    vline(g, 7, 8, 13, L.BROWN.l); // handle
    vline(g, 8, 8, 13, L.BROWN.d);
    px(g, 7, 10, c.pal.d); px(g, 8, 10, c.pal.d); // binding
    hline(g, 6, 9, 14, M); // end cap
    sparkle(g, 7, 7, c.pal, c.rarity);
  };

  FORMS.shield = function (g, c) {
    // Round buckler: set-colored face, seeded emblem, optional thorns.
    circle(g, 7.5, 7.5, 5.2, M);
    const seed = c.seed;
    const emblem = seed % 4;
    if (emblem === 0) { rect(g, 7, 7, 2, 2, c.pal.a); sparkle(g, 7, 7, c.pal, c.rarity); }
    else if (emblem === 1) {
      hline(g, 5, 10, 7, c.pal.a); vline(g, 7, 5, 10, c.pal.a);
      sparkle(g, 7, 7, c.pal, c.rarity);
    } else if (emblem === 2) {
      rect(g, 6, 6, 3, 3, c.pal.d); px(g, 7, 7, c.pal.a);
      sparkle(g, 7, 7, c.pal, c.rarity);
    } else {
      px(g, 7, 3, c.pal.a); px(g, 12, 7, c.pal.a); px(g, 7, 12, c.pal.a); px(g, 3, 7, c.pal.a);
      sparkle(g, 7, 3, c.pal, c.rarity);
    }
    if (c.flags.has('thorns')) {
      const thorns = [[3, 4], [12, 4], [2, 10], [12, 11], [4, 2]];
      const n = 2 + (seed % 2);
      for (let i = 0; i < n; i += 1) {
        const t = thorns[(seed + i * 2) % thorns.length];
        px(g, t[0], t[1], L.STEEL.l);
      }
    }
  };

  FORMS.vial = function (g, c) {
    // Hand vial: corked bottle with set-colored liquid.
    hline(g, 6, 9, 1, L.BROWN.l); // cork top
    hline(g, 7, 8, 2, L.BROWN.d); // cork neck
    vline(g, 7, 3, 5, M); vline(g, 8, 3, 5, M); // glass neck
    rect(g, 5, 6, 6, 1, M); // shoulders
    hline(g, 6, 9, 7, M);
    rect(g, 5, 8, 6, 4, M); // body y8..11
    hline(g, 6, 9, 12, M); // rounded bottom
    const seed = c.seed;
    const level = 8 + (seed % 2); // liquid level
    rect(g, 5, level, 6, 12 - level, c.pal.a);
    px(g, 6, 6, L.GLEAM); // glass gleam
    if ((seed >> 2) % 2 === 1) { px(g, 6, 10, c.pal.l); px(g, 8, 11, c.pal.l); } // bubbles
    if (c.flags.has('regal')) hline(g, 6, 9, 5, L.GOLD.l); // regal band
    sparkle(g, 7, level, c.pal, c.rarity); // gleam on the liquid surface
  };

  FORMS.helmet = function (g, c) {
    // Dome with cheek guards and an eye slit.
    hline(g, 6, 9, 2, M);
    hline(g, 5, 10, 3, M);
    rect(g, 4, 4, 8, 4, M); // y4..7
    hline(g, 3, 12, 8, M); // brim flare
    hline(g, 3, 4, 9, M); hline(g, 11, 12, 9, M); // cheek guards
    px(g, 3, 10, M); px(g, 12, 10, M);
    hline(g, 6, 9, 6, c.pal.d); // eye slit
    const seed = c.seed;
    const crest = seed % 3;
    if (crest === 0) hline(g, 7, 8, 1, c.pal.a); // crest ridge
    else if (crest === 1) { px(g, 7, 4, c.pal.a); px(g, 8, 4, c.pal.a); } // forehead gem
    else { vline(g, 7, 1, 2, c.pal.a); px(g, 8, 1, c.pal.a); } // plume
    sparkle(g, 7, 4, c.pal, c.rarity === 'common' ? 'common' : 'uncommon');
  };

  FORMS.plate = function (g, c) {
    // Body cuirass with a seeded chest emblem.
    hline(g, 5, 10, 2, M); // collar
    hline(g, 4, 11, 3, M);
    rect(g, 4, 4, 8, 6, M); // torso y4..9
    hline(g, 5, 10, 10, M); // waist
    hline(g, 6, 9, 11, M); // hip guard
    const seed = c.seed;
    const emblem = seed % 4;
    if (emblem === 0) {
      px(g, 7, 5, c.pal.a); px(g, 6, 6, c.pal.a); px(g, 7, 6, c.pal.a);
      px(g, 8, 6, c.pal.a); px(g, 7, 7, c.pal.a);
      sparkle(g, 7, 6, c.pal, c.rarity);
    } else if (emblem === 1) {
      px(g, 6, 6, c.pal.a); px(g, 8, 6, c.pal.a); px(g, 7, 7, c.pal.a);
      sparkle(g, 7, 7, c.pal, c.rarity);
    } else if (emblem === 2) {
      hline(g, 5, 10, 7, c.pal.a); px(g, 7, 6, c.pal.a); px(g, 8, 6, c.pal.a);
      sparkle(g, 7, 6, c.pal, c.rarity);
    } else {
      rect(g, 7, 6, 2, 2, c.pal.d); px(g, 7, 6, c.pal.a);
      sparkle(g, 7, 6, c.pal, c.rarity);
    }
    if ((seed >> 2) % 2 === 1) { px(g, 4, 3, c.pal.d); px(g, 11, 3, c.pal.d); } // shoulder studs
  };

  FORMS.cloak = function (g, c) {
    // Flowing cloak: collar band, widening body, seeded hem and folds.
    hline(g, 4, 11, 2, M); // collar
    rect(g, 4, 3, 8, 3, M); // y3..5
    rect(g, 3, 6, 10, 5, M); // y6..10
    const seed = c.seed;
    const hem = seed % 3;
    if (hem === 0) hline(g, 3, 12, 11, M);
    else if (hem === 1) { hline(g, 3, 12, 11, M); px(g, 6, 11, null); px(g, 9, 11, null); }
    else { hline(g, 4, 11, 11, M); px(g, 7, 12, M); px(g, 8, 12, M); }
    vline(g, 6, 4, 10, c.pal.d); // fold
    if ((seed >> 2) % 2 === 1) vline(g, 9, 4, 10, c.pal.d);
    px(g, 7, 2, c.pal.a); px(g, 8, 2, c.pal.a); // clasp
    px(g, 5, 4, L.GLEAM); // wisp gleam
    sparkle(g, 8, 2, c.pal, c.rarity);
  };

  FORMS.boots = function (g, c) {
    // Side-profile boot: shaft, foot, dark sole.
    rect(g, 5, 3, 5, 6, M); // shaft y3..8
    hline(g, 4, 11, 9, M);
    hline(g, 4, 12, 10, M);
    hline(g, 4, 12, 11, M);
    hline(g, 4, 12, 12, c.pal.d); // sole
    const seed = c.seed;
    hline(g, 5, 9, 3, c.pal.a); // cuff
    if ((seed >> 2) % 2 === 1) hline(g, 5, 9, 4, c.pal.a); // taller cuff
    const buckleY = 6 + (seed % 2);
    px(g, 6, buckleY, c.pal.a); // buckle
    if ((seed >> 4) % 2 === 1) px(g, 12, 10, c.pal.l); // toe cap highlight
  };

  FORMS.ring = function (g, c) {
    // Band with a seeded top gem; uncommon/rare may grow side stones.
    circle(g, 7.5, 9.5, 4.6, M);
    circle(g, 7.5, 9.5, 2.2, L.SENT_HOLE); // finger hole (stays transparent)
    rect(g, 6, 3, 4, 2, M); // setting
    const seed = c.seed;
    const gem = seed % 4;
    if (c.flags.has('vialGem')) {
      px(g, 8, 1, c.pal.a); px(g, 7, 2, c.pal.a); px(g, 8, 2, c.pal.a);
      rect(g, 6, 3, 4, 1, c.pal.a); px(g, 7, 4, c.pal.a);
      sparkle(g, 8, 2, c.pal, c.rarity);
    } else if (gem === 0) {
      rect(g, 7, 2, 2, 2, c.pal.a);
      sparkle(g, 7, 2, c.pal, c.rarity);
    } else if (gem === 1) {
      px(g, 7, 1, c.pal.a); px(g, 6, 2, c.pal.a); px(g, 7, 2, c.pal.a);
      px(g, 8, 2, c.pal.a); px(g, 7, 3, c.pal.a);
      sparkle(g, 7, 2, c.pal, c.rarity);
    } else if (gem === 2) {
      rect(g, 6, 2, 4, 2, c.pal.a);
      sparkle(g, 7, 2, c.pal, c.rarity);
    } else {
      px(g, 7, 2, c.pal.a); px(g, 8, 2, c.pal.a);
      sparkle(g, 7, 2, c.pal, c.rarity);
    }
    const stones = c.rarity === 'common' ? 0 : 1 + (seed % 2);
    if (stones >= 1) px(g, 4, 8, c.pal.a);
    if (stones >= 2) px(g, 11, 8, c.pal.a);
  };

  FORMS.necklace = function (g, c) {
    // Chain V + seeded pendant (stone / locket / coin).
    const chain = [[2, 1], [3, 2], [4, 3], [5, 4], [6, 5]];
    for (const [x, y] of chain) { px(g, x, y, M); px(g, 15 - x, y, M); }
    px(g, 7, 6, M); px(g, 8, 6, M); // bail
    const seed = c.seed;
    const pendant = c.pendant;
    if (pendant === 'locket') {
      circle(g, 7.5, 9.5, 3.2, M);
      hline(g, 5, 10, 9, c.pal.d); // seam
      sparkle(g, 7, 8, c.pal, c.rarity);
    } else if (pendant === 'coin') {
      circle(g, 7.5, 9.5, 3.4, M);
      px(g, 7, 9, c.pal.d); px(g, 7, 10, c.pal.d); px(g, 8, 10, c.pal.a); // crescent mark
      sparkle(g, 8, 8, c.pal, c.rarity);
    } else {
      hline(g, 6, 9, 7, M);
      hline(g, 5, 10, 8, M);
      hline(g, 5, 10, 9, M);
      hline(g, 6, 9, 10, M);
      if ((seed >> 2) % 2 === 1) px(g, 7, 8, c.pal.l); // facet
      sparkle(g, 8, 8, c.pal, c.rarity);
    }
    if ((seed >> 4) % 2 === 1) px(g, 5, 4, c.pal.a); // chain bead
  };

  FORMS.charm = function (g, c) {
    // Carried trinket: cord loop + seeded gem body, facets, fringe.
    rect(g, 7, 1, 2, 3, L.BROWN.l); // cord
    const seed = c.seed;
    const body = seed % 4;
    const facet = (seed >> 2) % 3;
    if (body === 0) { // teardrop
      px(g, 7, 4, M); px(g, 8, 4, M);
      hline(g, 6, 9, 5, M);
      rect(g, 5, 6, 6, 4, M);
      hline(g, 6, 9, 10, M);
      hline(g, 7, 8, 11, M);
    } else if (body === 1) { // hexagon
      hline(g, 6, 9, 4, M);
      rect(g, 5, 5, 6, 5, M);
      hline(g, 6, 9, 10, M);
    } else if (body === 2) { // kite + tail
      px(g, 7, 4, M); px(g, 8, 4, M);
      hline(g, 6, 9, 5, M);
      rect(g, 5, 6, 6, 3, M);
      hline(g, 6, 9, 9, M);
      hline(g, 7, 8, 10, M);
      px(g, 7, 11, c.pal.d); px(g, 8, 11, c.pal.d);
    } else { // round
      circle(g, 7.5, 8, 3.6, M);
      px(g, 7, 12, M); px(g, 8, 12, M);
    }
    if (facet === 1) vline(g, 7, 5, 9, c.pal.l);
    else if (facet === 2) { px(g, 6, 6, c.pal.l); px(g, 7, 7, c.pal.l); px(g, 8, 8, c.pal.l); }
    const fringe = (seed >> 4) % 3;
    if (fringe === 1) { px(g, 6, 12, c.pal.d); px(g, 8, 12, c.pal.d); }
    else if (fringe === 2) { px(g, 5, 12, c.pal.d); px(g, 7, 13, c.pal.d); px(g, 9, 12, c.pal.d); }
    px(g, 7, 2, c.pal.a); px(g, 8, 2, c.pal.a); // cord beads
    sparkle(g, 7, 6, c.pal, c.rarity);
  };

  // ---- render pipeline -------------------------------------------------------

  function render(def) {
    const pal = L.paletteFor(def.set);
    const seed = L.hashSeed(def.id);
    const form = formFor(def);
    const g = L.newGrid();
    const c = {
      def, pal, seed, rarity: def.rarity,
      flags: flagsFor(def, form),
      pendant: def.slot === 'necklace' ? pendantFor(def) : null,
    };
    FORMS[form](g, c);
    L.shadeAndOutline(g, pal);
    return { form, grid: g };
  }

  return { render, formFor, pendantFor, flagsFor, FORMS };
})();