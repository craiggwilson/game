// The presentation layer: HUD, doll/pack/belt panels, drag & drop, tooltips,
// reward cards, battle pacing, and the battle log. Reads the engine strictly
// through the CONTRACT.md API, so the mock and the real engine are swappable.
'use strict';

(function () {
  const GAME = (window.GAME = window.GAME || {});

  // Pacing constants mirrored from prototype/src/playback.rs.
  const STRIKE_PAUSE_MS = 300;
  const ROUND_PAUSE_MS = 700;

  const ARCHETYPE_ICON = { physical: 'item_physical', magic: 'item_magic', artifact: 'item_artifact' };
  const POTION_ICON = { healing: 'potion_healing', purifying: 'potion_purifying', potency: 'potion_potency' };
  const RARITY_LABEL = { common: 'Common', uncommon: 'Uncommon', rare: 'Rare', null: 'Innate' };

  // The doll's compact 3x3: null marks the empty center-adjacent cell.
  const DOLL_CELLS = [
    { slot: 'necklace', label: 'Neck' }, { slot: 'helmet', label: 'Head' }, null,
    { slot: 'hand', pair: 0, label: 'Hand' }, { slot: 'body', label: 'Chest' }, { slot: 'hand', pair: 1, label: 'Hand' },
    { slot: 'ring', pair: 0, label: 'Ring' }, { slot: 'boots', label: 'Boots' }, { slot: 'ring', pair: 1, label: 'Ring' },
  ];

  const EFFECT_TEXT = {
    applyPoison: (e) => `poison ${e.damagePerTick}/tick for ${e.rounds} rounds`,
    grantAttack: (e) => `grants ${e.damageType} ${e.potency}`,
    critChance: (e) => `crit chance +${e.amount}‰`,
    critDamage: (e) => `crit damage +${e.amount}‰`,
    dodge: (e) => `dodge +${e.amount}‰`,
    counterChance: (e) => `counter +${e.amount}‰`,
    stunChance: (e) => `stun +${e.amount}‰`,
    luck: (e) => `luck +${e.amount}‰`,
    potency: (e) => `potency +${e.amount}‰`,
    purify: () => 'purifies',
    rebuildShield: (e) => `rebuilds ${e.which} shield +${e.amount}`,
    resist: (e) => `${e.damageType} resistance +${e.amount}`,
    stability: (e) => `stability ${e.amount >= 0 ? '+' : ''}${e.amount}`,
  };

  // ===== tiny DOM helpers =====

  function el(tag, className, text) {
    const node = document.createElement(tag);
    if (className) node.className = className;
    if (text !== undefined) node.textContent = text;
    return node;
  }

  function button(className, text, onClick) {
    const node = el('button', className, text);
    node.type = 'button';
    node.addEventListener('click', onClick);
    return node;
  }

  function icon(imgFile, size) {
    const img = el('img', 'icon');
    img.src = 'assets/sprites/' + imgFile + '.png';
    img.alt = '';
    img.width = size;
    img.height = size;
    return img;
  }

  // Per-item art when the art lane has delivered assets/sprites/items/<id>.png;
  // the generic archetype icon otherwise (the directory may arrive late or be
  // missing entirely — the onerror fallback covers both).
  function itemIcon(item, size) {
    const img = el('img', 'icon');
    img.alt = '';
    img.width = size;
    img.height = size;
    const fallback = 'assets/sprites/' + (ARCHETYPE_ICON[item.archetype] || 'placeholder') + '.png';
    img.onerror = () => {
      img.onerror = null; // one fallback attempt, never a loop
      img.src = fallback;
    };
    img.src = item && item.id ? 'assets/sprites/items/' + item.id + '.png' : fallback;
    return img;
  }

  const RARITY_TIER_CLASS = { common: 'tier-common', uncommon: 'tier-uncommon', rare: 'tier-rare' };
  const RARITY_BORDER = { common: '#6a7078', uncommon: '#4d80cc', rare: '#e6b450' };

  // ===== boot =====

  const dom = {};
  let game = null;
  let scene = null;
  let snapshot = null;
  let prevPhase = null;
  let lastOffersKey = null;

  const pace = { timer: null, running: false, speed: 1, paused: false, agencyWait: false };
  const drag = { active: false, source: null, ghost: null, selected: null };
  let bannerTimer = null;
  // Set on the reward → manage transition: drives the "Wave N — Prepare"
  // interstitial and the one-time attention pulse on Start Battle.
  let manageAttention = false;
  // Wall-clock battle timing for the manage briefing: startBattle stamps the
  // start; the battle → reward/runEnd transition stamps the duration. The
  // engine carries no clocks, so the UI measures its own.
  let battleStartMs = 0;
  let lastBattleMs = null;

  const TYPE_DOT = { physical: '#e8e4c8', solar: '#e6b450', lunar: '#a98ae0', poison: '#77c85a' };
  const TYPE_FULL = { physical: 'Physical', solar: 'Solar', lunar: 'Lunar', poison: 'Poison' };

  async function boot() {
    cacheDom();
    // `#engine=mock` forces the scripted mock even when the real engine is
    // loaded — the verification hook for headless shots.
    const params = new URLSearchParams(location.hash.replace(/^#/, ''));
    const forceMock = params.get('engine') === 'mock';
    const createGame = await pickCreateGame(forceMock);
    if (!createGame) {
      dom.center.innerHTML = '';
      dom.center.appendChild(el('div', 'boot-error', 'No engine found: load src/engine-wasm.js, src/engine.game.js, or src/mock.js.'));
      return;
    }
    // The wasm adapter's createGame is async; awaiting a plain function is
    // a no-op, so one path covers the wasm bridge, the JS engine, and the mock.
    game = await createGame({ seed: 85 });
    scene = GAME.scene.create(dom.scene);
    // Kill essence orbs fly to the REAL HUD counter (its rect is measured at
    // spawn — the HUD wraps), and pulse on arrival so every kill reads the
    // same way: burst → flight → counter pulse.
    scene.setOrbTarget(dom.hudEssence);
    scene.onOrbArrive = pulseHudEssence;
    // Test hook: headless probes assert scene internals (unit counts after
    // deaths, orb targeting) without a public API for it.
    GAME.debugScene = scene;
    game.subscribe((next) => {
      snapshot = next;
      // Clear the previous battle's units BEFORE the new snapshot spawns its
      // own — clearing after would wipe the live formation for a frame. A
      // retreat rebuilds the battle mid-phase (round resets to 0), so the
      // revived formation clears its own corpses too.
      const enteringBattle = prevPhase !== 'battle' && next.phase === 'battle';
      const battleRestarted = prevPhase === 'battle' && next.phase === 'battle'
        && next.battle && next.battle.round === 0;
      if (enteringBattle || battleRestarted) scene.clearUnits();
      scene.setSnapshot(next);
      render();
    });
    wireControls();
    snapshot = game.getState();
    scene.setSnapshot(snapshot);
    applyHash(snapshot);
    render();
  }

  // Prefer the WASM bridge over the real Rust core, then the JS engine
  // port, then the scripted mock. The wasm bridge degrades gracefully:
  // a failed init rejects `ready`, which drops through to the next choice.
  async function pickCreateGame(forceMock) {
    if (!forceMock && GAME.engineWasm && GAME.engineWasm.createGame) {
      try {
        await GAME.engineWasm.ready;
        return GAME.engineWasm.createGame;
      } catch (error) {
        console.warn('wasm engine unavailable — falling back to the JS engine', error);
      }
    }
    if (!forceMock && GAME.engine && GAME.engine.createGame) return GAME.engine.createGame;
    return GAME.mock && GAME.mock.createGame;
  }

  function cacheDom() {
    for (const id of ['hud-wave', 'hud-phase', 'hud-health-fill', 'hud-health-text', 'hud-essence',
      'hud-stability', 'hud-weight', 'hud-preview', 'hud-state', 'btn-autobattle', 'btn-retreat',
      'btn-pause', 'speed-group', 'btn-log', 'seed-input', 'btn-newrun', 'doll-grid', 'doll-stats',
      'pack-slots', 'pack-count', 'belt-slots', 'innates-list', 'scene', 'center', 'action-bar',
      'wave-banner', 'reward-overlay', 'runend-overlay', 'log', 'log-panel', 'banner', 'tooltip',
      'drag-ghost', 'foe-title', 'foe-list', 'trash-zone', 'player-block', 'char-sheet',
      'sets-section', 'manage-briefing', 'compare-popup', 'belt-count', 'replace-chip']) {
      dom[id.replace(/-(\w)/g, (m, c) => c.toUpperCase())] = document.getElementById(id);
    }
    dom.tooltip.hidden = true;
  }

  // ===== controls =====

  function wireControls() {
    dom.btnAutobattle.addEventListener('click', () => act(game.toggleAutobattle()));
    dom.btnRetreat.addEventListener('click', () => act(game.retreat()));
    dom.btnPause.addEventListener('click', () => {
      pace.paused = !pace.paused;
      if (!pace.paused) resumePacing();
      else cancelPace();
      render();
    });
    for (const btn of dom.speedGroup.querySelectorAll('button')) {
      btn.addEventListener('click', () => {
        pace.speed = Number(btn.dataset.speed);
        if (!pace.paused) {
          cancelPace();
          resumePacing();
        }
        render();
      });
    }
    dom.btnLog.addEventListener('click', () => {
      dom.logPanel.classList.toggle('hidden');
      render();
    });
    dom.btnNewrun.addEventListener('click', () => {
      const seed = dom.seedInput.value === '' ? undefined : Number(dom.seedInput.value);
      act(game.newRun(seed));
    });
    dom.scene.addEventListener('click', (event) => {
      const hit = scene.hitTest(event.offsetX, event.offsetY);
      if (hit && hit.kind === 'enemy') act(game.designate(hit.id));
    });
    // Click-select → click-trash: the confirm-free discard path.
    dom.trashZone.addEventListener('click', () => {
      const selected = drag.selected;
      if (!selected) {
        showBanner('select an item first, then click the trash — or drag it here');
        return;
      }
      drag.selected = null;
      discardItem(selected);
    });
    // No stuck popups in any path: a canceled drag (pointercancel, window
    // blur) cleans up everything the pointer capture was holding.
    const cancelDrag = () => {
      if (drag.active) abortDrag();
    };
    document.addEventListener('pointercancel', cancelDrag);
    window.addEventListener('blur', cancelDrag);
    window.addEventListener('resize', () => scene.resize());
  }

  // Aborts an in-flight drag without completing a drop: every popup, the
  // ghost, and the highlights go, and normal hover behavior resumes.
  function abortDrag() {
    drag.active = false;
    drag.source = null;
    dom.dragGhost.hidden = true;
    hideComparePopup();
    hideReplaceChip();
    hideTooltipNow();
    clearRelations();
    clearDropHighlights();
    render();
  }

  // The trash's engine call, degrading quietly when the engine build has no
  // discard action yet (banner the gap, never throw).
  function discardItem(source) {
    if (typeof game.discard !== 'function') {
      showBanner('this engine build has no discard action — the item stays');
      return;
    }
    const zone = source.kind === 'pack' ? 'pack' : 'loadout';
    const result = game.discard(zone, source.index);
    if (!result.ok) {
      dom.trashZone.classList.add('reject');
      setTimeout(() => dom.trashZone.classList.remove('reject'), 450);
      showBanner(result.message);
    } else {
      act(result);
    }
  }

  // Run an engine action, surfacing its message in the banner.
  function act(result) {
    if (result && result.message) showBanner(result.message);
    return result;
  }

  function showBanner(message) {
    dom.banner.textContent = message;
    dom.banner.classList.add('flash');
    if (bannerTimer) clearTimeout(bannerTimer);
    bannerTimer = setTimeout(() => dom.banner.classList.remove('flash'), 2400);
  }

  let essencePulseTimer = null;
  function pulseHudEssence() {
    dom.hudEssence.classList.add('pulse');
    if (essencePulseTimer) clearTimeout(essencePulseTimer);
    essencePulseTimer = setTimeout(() => dom.hudEssence.classList.remove('pulse'), 350);
  }

  // Hides the plain tooltip immediately (drag start, drag guards). The
  // pointerover handler refuses to rebuild it while a drag is active.
  function hideTooltipNow() {
    dom.tooltip.hidden = true;
    tooltipTarget = null;
  }

  // ===== battle pacing =====

  function cancelPace() {
    if (pace.timer) {
      clearTimeout(pace.timer);
      pace.timer = null;
    }
  }

  function resumePacing() {
    if (!snapshot || snapshot.phase !== 'battle' || pace.paused) return;
    if (pace.agencyWait || !snapshot.autobattle) return;
    if (pace.timer || pace.running) return;
    pace.timer = setTimeout(stepOnce, STRIKE_PAUSE_MS / pace.speed);
  }

  function stepOnce() {
    pace.timer = null;
    // The running flag keeps the render-triggered resumePacing from
    // double-scheduling while game.step()'s notification re-renders.
    pace.running = true;
    try {
      if (!snapshot || snapshot.phase !== 'battle' || pace.paused) return;
      const result = game.step();
      if (result.kind === 'exchange') {
        scene.feed(result.event);
        pace.timer = setTimeout(stepOnce, STRIKE_PAUSE_MS / pace.speed);
      } else if (result.kind === 'roundComplete') {
        if (result.outcome === 'ongoing') {
          if (snapshot.autobattle) {
            pace.timer = setTimeout(stepOnce, ROUND_PAUSE_MS / pace.speed);
          } else {
            pace.agencyWait = true;
            render();
          }
        }
        // victory/defeat: the engine changed phase; the subscription re-rendered.
      }
    } finally {
      pace.running = false;
    }
  }

  function resolveRound() {
    pace.agencyWait = false;
    stepOnce();
  }

  // ===== hash-driven headless shots =====
  // #phase=manage|battle|reward|runEnd drives the game to that phase; an
  // optional &steps=N leaves the battle mid-fight after N exchanges.
  function applyHash(current) {
    let params;
    try {
      params = new URLSearchParams(location.hash.replace(/^#/, ''));
    } catch {
      return;
    }
    // `&freeze=1` stops the pacer so a shot lands exactly where the driving
    // left it — the deterministic-screenshot hook. It also suppresses entry
    // animations, which headless virtual time does not reliably complete.
    if (params.get('freeze') === '1') {
      pace.paused = true;
      cancelPace();
      document.body.classList.add('no-anim');
    }
    const target = params.get('phase');
    if (!target) return;
    const steps = parseInt(params.get('steps') || '6', 10);
    let guard = 0;
    while (guard += 1, guard < 400) {
      const s = game.getState();
      if (target === 'battle') {
        if (s.phase === 'manage') {
          game.startBattle();
          for (let i = 0; i < steps; i += 1) {
            const r = game.step();
            if (r.kind !== 'exchange') break;
          }
          break;
        }
        if (s.phase !== 'battle') break;
        const r = game.step();
        if (r.kind !== 'exchange') break;
      } else {
        if (s.phase === target) break;
        if (s.phase === 'manage') game.startBattle();
        else if (s.phase === 'battle') {
          const r = game.step();
          if (r.kind === 'error') break;
        } else if (s.phase === 'reward') {
          game.chooseReward(0);
        } else break;
      }
    }
  }

  // ===== render =====

  function render() {
    if (!snapshot) return;
    // Rebuilds drop the highlighted nodes anyway; the body-level chip is
    // cleared explicitly so it can never outlive the hover that raised it.
    clearRelations();
    hideReplaceChip();
    if (prevPhase === 'reward' && snapshot.phase === 'manage') {
      manageAttention = true;
      showPrepareInterstitial();
    }
    // The battle → reward/runEnd transition stamps the wall-clock duration
    // the manage briefing reports alongside the engine's battleSummary.
    if (prevPhase === 'battle' && snapshot.phase !== 'battle' && battleStartMs) {
      lastBattleMs = performance.now() - battleStartMs;
      battleStartMs = 0;
    }
    if (snapshot.phase !== 'manage') manageAttention = false;
    renderHud();
    renderDoll();
    renderCharSheet();
    renderSets();
    renderPackAndBelt();
    renderBestiary();
    renderPlayerBlock();
    renderActionBar();
    renderManageBriefing();
    renderLog();
    renderOverlays();
    // The trash is a manage-and-reward affordance: a blocked reward is
    // trashed, not endured (the engine extends discard to both phases).
    dom.trashZone.classList.toggle('hidden',
      snapshot.phase !== 'manage' && snapshot.phase !== 'reward');
    if (prevPhase !== 'battle' && snapshot.phase === 'battle') {
      showWaveBanner();
    }
    prevPhase = snapshot.phase;
    // The autobattle clock self-arms whenever a battle is live and unhalted.
    if (snapshot.phase === 'battle') resumePacing();
    else pace.agencyWait = false;
    // Canvas sync AFTER the DOM mutations above: the action bar's content
    // decides #center's height, and without a frame (headless shots) the
    // ResizeObserver would leave the canvas stale over the bar. resize()
    // is a no-op when nothing moved.
    if (scene) scene.resize();
  }

  // ----- manage-phase briefing: the big Start Battle call-to-action plus
  // the last-battle and session summaries (engine battleSummary/sessionTotals
  // when present; the wall-clock duration is measured here) -----

  function doStartBattle() {
    battleStartMs = performance.now();
    act(game.startBattle());
  }

  function renderManageBriefing() {
    const wrap = dom.manageBriefing;
    const s = snapshot;
    if (s.phase !== 'manage') {
      wrap.classList.add('hidden');
      wrap.replaceChildren();
      return;
    }
    wrap.classList.remove('hidden');
    wrap.replaceChildren();
    // The unmistakable next action: a giant primary button centered over the
    // scene, with the incoming formation visible behind it.
    const center = el('div', 'briefing-center');
    const start = button('mega-start' + (manageAttention ? ' attention' : ''), '⚔ START BATTLE', doStartBattle);
    center.appendChild(start);
    wrap.appendChild(center);
    const strip = el('div', 'briefing-strip');
    strip.appendChild(briefingBlock('Last battle', lastBattleRows(s)));
    strip.appendChild(briefingBlock('Session so far', sessionRows(s)));
    wrap.appendChild(strip);
  }

  function briefingBlock(title, rows) {
    const block = el('div', 'briefing-block');
    block.appendChild(el('div', 'briefing-title', title));
    if (rows.length === 0) {
      block.appendChild(el('div', 'briefing-empty', '(nothing recorded yet)'));
      return block;
    }
    for (const [label, value] of rows) {
      const row = el('div', 'briefing-row');
      row.appendChild(el('span', 'briefing-label', label));
      row.appendChild(el('span', 'briefing-value', value));
      block.appendChild(row);
    }
    return block;
  }

  function lastBattleRows(s) {
    const rows = [];
    const sum = s.battleSummary;
    if (sum) {
      rows.push(['wave', `${sum.wave}`]);
      rows.push(['rounds', `${sum.rounds}`]);
      rows.push(['damage dealt', `${sum.damageDealt}`]);
      rows.push(['damage taken', `${sum.damageTaken}`]);
      rows.push(['kills', `${sum.kills}`]);
      rows.push(['essence gained', `☀${sum.essenceSolar} ☾${sum.essenceLunar}`]);
    } else {
      rows.push(['note', 'the engine reports no summary']);
    }
    if (lastBattleMs !== null) {
      rows.push(['duration', `${(lastBattleMs / 1000).toFixed(1)}s`]);
    }
    return rows;
  }

  function sessionRows(s) {
    const tot = s.sessionTotals;
    if (!tot) return [];
    return [
      ['battles won', `${tot.battlesWon}`],
      ['retreats', `${tot.retreats}`],
      ['rewards taken', `${tot.rewardsTaken}`],
      ['rewards skipped', `${tot.rewardsSkipped}`],
      ['damage dealt', `${tot.damageDealt}`],
      ['damage taken', `${tot.damageTaken}`],
      ['kills', `${tot.kills}`],
    ];
  }

  function showPrepareInterstitial() {
    dom.waveBanner.textContent = `WAVE ${snapshot.wave} — PREPARE`;
    dom.waveBanner.classList.remove('show');
    void dom.waveBanner.offsetWidth;
    dom.waveBanner.classList.add('show');
  }

  function renderHud() {
    const s = snapshot;
    dom.hudWave.textContent = `Wave ${s.wave}`;
    dom.hudPhase.textContent = s.phase === 'runEnd' ? 'run end' : s.phase;
    const fraction = Math.max(0, s.health / s.maxHealth);
    dom.hudHealthFill.style.width = `${fraction * 100}%`;
    dom.hudHealthText.textContent = `${s.health}/${s.maxHealth}`;
    dom.hudEssence.replaceChildren(
      el('span', 'essence solar', `☀ ${s.solar ?? 0}`),
      el('span', 'essence lunar', `☾ ${s.lunar ?? 0}`),
    );
    dom.hudStability.textContent = `stab ${s.stability}${s.effectiveStability !== s.stability ? ` → ${s.effectiveStability}` : ''}`;
    dom.hudWeight.textContent = `wt ${s.weight.carried}/${s.weight.capacity}`;
    dom.hudPreview.textContent = `strike ${s.strikePreview}`;
    dom.hudState.textContent = stateLabel(s.state);
    dom.hudState.className = 'hud-state state-' + s.state.kind;
    dom.btnAutobattle.textContent = s.autobattle ? 'Autobattle: ON' : 'Autobattle: OFF';
    dom.btnAutobattle.classList.toggle('on', s.autobattle);
    dom.btnRetreat.textContent = s.retreatSpent ? 'Retreat (spent)' : 'Retreat';
    dom.btnRetreat.disabled = s.retreatSpent || s.phase !== 'battle';
    dom.btnPause.textContent = pace.paused ? '▶ Resume' : '❚❚ Pause';
    for (const btn of dom.speedGroup.querySelectorAll('button')) {
      btn.classList.toggle('active', Number(btn.dataset.speed) === pace.speed && !pace.paused);
    }
    dom.btnLog.classList.toggle('active', !dom.logPanel.classList.contains('hidden'));
  }

  function stateLabel(state) {
    if (state.kind === 'unique') return `Unique — ${state.ability}`;
    if (state.kind === 'transformed') return `Transformed (${state.type}, ${state.ticks})`;
    if (state.kind === 'corrupted') return `Corrupted (${state.ticks})`;
    return 'Blank';
  }

  function showWaveBanner() {
    dom.waveBanner.textContent = `WAVE ${snapshot.wave}`;
    dom.waveBanner.classList.remove('show');
    // Force a reflow so the sweep animation restarts on every wave.
    void dom.waveBanner.offsetWidth;
    dom.waveBanner.classList.add('show');
  }

  // ----- left: equipment doll -----

  function loadoutForSlot(slot, pair) {
    const worn = snapshot.loadout.filter((item) => item.slot === slot);
    return worn[pair || 0] || null;
  }

  function loadoutIndexFor(item) {
    return snapshot.loadout.indexOf(item);
  }

  function renderDoll() {
    dom.dollGrid.replaceChildren();
    for (const cell of DOLL_CELLS) {
      if (!cell) {
        const center = el('div', 'doll-center');
        center.appendChild(icon('player', 56));
        dom.dollGrid.appendChild(center);
        continue;
      }
      const item = loadoutForSlot(cell.slot, cell.pair);
      const slot = el('div', 'slot doll-slot' + (item ? ' filled' + (item.rarity ? ' rarity-' + item.rarity : '') : ''), '');
      slot.dataset.zone = 'doll';
      // data-slot powers the hover placement highlight: every cell of the
      // item's slot type lights up (hand → both hand cells, ring → both…).
      slot.dataset.slot = cell.slot;
      slot.appendChild(el('div', 'slot-label', cell.label));
      if (item) {
        slot.appendChild(itemIcon(item, 34));
        slot.dataset.kind = 'loadout';
        slot.dataset.index = String(loadoutIndexFor(item));
        attachItemHandlers(slot, item);
      } else {
        // An empty doll slot is still a click-target for a selected pack item.
        slot.addEventListener('pointerup', () => clickSelect('loadout', -1, null));
      }
      if (drag.selected && drag.selected.kind === 'loadout' &&
          Number(slot.dataset.index || -1) === drag.selected.index) {
        slot.classList.add('selected');
      }
      dom.dollGrid.appendChild(slot);
    }
  }

  // ----- left: the character sheet (the authoritative detail; the HUD is the
  // quick-glance strip) -----

  function renderCharSheet() {
    const s = snapshot;
    const sheet = dom.charSheet;
    sheet.replaceChildren();
    const battle = s.battle;
    // The run-level fold between waves (the engine computes it); the live
    // combatant's profile in battle. Never a hardcoded profile — the rules
    // grant the player no base chances, only item folds.
    const chances = battle ? battle.player.chances
      : s.chances || { crit: 0, critDamage: 0, dodge: 0, stun: 0, counter: 0, luck: 0 };
    sheet.appendChild(sheetGroup('Attack', [
      ['strike preview', `${s.strikePreview ?? 0}`, false, 'strike'],
      ...(s.potencyBuff > 0 ? [['potency buff', `+${s.potencyBuff}‰ readied`, false, 'potency-buff']] : []),
    ]));
    sheet.appendChild(sheetGroup('Chances', [
      ['crit', `${chances.crit ?? 0}‰`, false, 'crit'],
      ['crit damage', `${chances.critDamage ?? 0}‰`, false, 'crit-damage'],
      ['dodge', `${chances.dodge ?? 0}‰`, false, 'dodge'],
      ['counter', `${chances.counter ?? 0}‰`, false, 'counter'],
      ['stun', `${chances.stun ?? 0}‰`, false, 'stun'],
      ['luck', `${chances.luck ?? 0}‰`, false, 'luck'],
    ]));
    const solar = s.solar ?? 0;
    const lunar = s.lunar ?? 0;
    const state = s.state || { kind: 'blank' };
    sheet.appendChild(sheetGroup('Energy & Stability', [
      ['solar', `${solar}`, false, 'solar'],
      ['lunar', `${lunar}`, false, 'lunar'],
      ['signature', `${solar + lunar}`, false, 'signature'],
      ['state', `${stateLabel(state)} — ${stateMeaning(state)}`, true, 'state'],
      ['stability', s.effectiveStability !== s.stability
        ? `${s.stability} → ${s.effectiveStability}` : `${s.stability}`, false, 'stability'],
    ]));
    sheet.appendChild(sheetGroup('Load', [
      ['weight', `${s.weight ? s.weight.carried : 0}/${s.weight ? s.weight.capacity : 0}`, false, 'weight'],
    ]));
  }

  function sheetGroup(header, rows) {
    const group = el('div', 'sheet-group');
    group.appendChild(el('div', 'sheet-header', header));
    // Two-column grid rows keep the sheet short enough that the right pane
    // rarely scrolls; a `wide` row spans both columns (long values). Each
    // row carries a data-sheet-row key so hover highlights can find it.
    const grid = el('div', 'sheet-rows');
    for (const [label, value, wide, key] of rows) {
      const row = el('div', 'sheet-row' + (wide ? ' wide' : ''));
      if (key) row.dataset.sheetRow = key;
      row.appendChild(el('span', 'sheet-label', label));
      row.appendChild(el('span', 'sheet-value', value));
      grid.appendChild(row);
    }
    group.appendChild(grid);
    return group;
  }

  function stateMeaning(state) {
    if (state.kind === 'unique') return 'ascended, the signature is spent';
    if (state.kind === 'transformed') return `wielding ${state.type} power for ${state.ticks} more rounds`;
    if (state.kind === 'corrupted') return `unstable for ${state.ticks} more rounds — purify or stabilize`;
    return 'no lifecycle state';
  }

  // ----- left: sets & affinity (hidden entirely when the engine build has no
  // sets field — graceful degradation, never a throw) -----

  function renderSets() {
    const section = dom.setsSection;
    const sets = snapshot.sets;
    if (!Array.isArray(sets) || sets.length === 0 && !snapshot.affinity) {
      section.classList.add('hidden');
      section.replaceChildren();
      return;
    }
    section.classList.remove('hidden');
    section.replaceChildren();
    section.appendChild(el('div', 'panel-title', 'Sets'));
    for (const set of sets) {
      section.appendChild(setRow(set));
    }
    if (snapshot.affinity) {
      section.appendChild(el('div', 'affinity-row',
        `${snapshot.affinity.name} — +${snapshot.affinity.potencyPermilles}‰ potency`));
    }
  }

  function setRow(set) {
    const row = el('div', 'set-row' + (set.active ? ' active' : ''));
    // data-set-id powers the hover set highlight.
    row.dataset.setId = set.id;
    const head = el('div', 'set-head');
    head.appendChild(el('span', 'set-name', set.name));
    head.appendChild(el('span', 'set-count', `${set.equipped}/${set.total}`));
    if (set.active) head.appendChild(el('span', 'set-active-mark', '✓ ACTIVE'));
    row.appendChild(head);
    // Progress track: one pip per catalog member, filled by equipped count,
    // the threshold pip outlined so the activation point reads at a glance.
    const pips = el('div', 'set-pips');
    for (let i = 0; i < set.total; i += 1) {
      const pip = el('span', 'set-pip' + (i < set.equipped ? ' filled' : ''));
      if (i === set.threshold - 1) pip.classList.add('threshold');
      pips.appendChild(pip);
    }
    row.appendChild(pips);
    row.appendChild(el('div', 'set-bonus', `${set.bonusName} — ${set.bonusBlurb}`));
    return row;
  }

  // ----- left: pack, belt, innates (rendered from the right-hand ids so the
  // drag & drop wiring is untouched by the panel move) -----

  function renderPackAndBelt() {
    dom.packCount.textContent = `${snapshot.pack.length}/4`;
    dom.packSlots.replaceChildren();
    for (let i = 0; i < 4; i += 1) {
      const item = snapshot.pack[i];
      const slot = el('div', 'slot pack-slot' + (item ? ' filled' + (item.rarity ? ' rarity-' + item.rarity : '') : ''));
      slot.dataset.zone = 'pack';
      if (item) {
        slot.appendChild(itemIcon(item, 34));
        slot.dataset.kind = 'pack';
        slot.dataset.index = String(i);
        attachItemHandlers(slot, item);
        if (drag.selected && drag.selected.kind === 'pack' && drag.selected.index === i) {
          slot.classList.add('selected');
        }
      } else {
        slot.appendChild(el('div', 'slot-label', 'empty'));
        // An empty pack slot is still a click-target for a selected doll item.
        slot.addEventListener('pointerup', () => clickSelect('pack', i, null));
      }
      dom.packSlots.appendChild(slot);
    }
    dom.beltSlots.replaceChildren();
    // Belt capacity: the contract's snapshot carries no capacity field and
    // the engine exposes no balance constants, so the fixed
    // POTION_BELT_CAPACITY (3, potions.rs) is hardcoded until it does.
    dom.beltCount.textContent = `${snapshot.belt.length}/3`;
    snapshot.belt.forEach((potion, i) => {
      const slot = el('div', 'slot belt-slot filled');
      slot.appendChild(icon(POTION_ICON[potion.id], 30));
      slot.dataset.kind = 'belt';
      slot.dataset.index = String(i);
      if (snapshot.battle && snapshot.battle.queuedPotion === i) slot.classList.add('queued');
      slot.addEventListener('click', () => {
        if (snapshot.phase === 'manage') {
          act(game.drinkPotion(i));
        } else if (snapshot.phase === 'battle') {
          act(snapshot.autobattle ? game.queuePotion(i) : game.drink(i));
        }
      });
      attachTooltip(slot, { type: 'potion', potion });
      dom.beltSlots.appendChild(slot);
    });
    if (snapshot.belt.length === 0) {
      dom.beltSlots.appendChild(el('div', 'slot-label dim', '(belt empty)'));
    }
    dom.innatesList.replaceChildren();
    if (snapshot.innates.length === 0) {
      dom.innatesList.appendChild(el('div', 'slot-label dim', '(no innates awakened)'));
    }
    for (const innate of snapshot.innates) {
      const row = el('div', 'innate-row');
      row.appendChild(el('span', 'innate-name', innate.name));
      row.appendChild(el('span', 'innate-detail', `+${innate.potencyPermilles}‰ · stab ${innate.stability >= 0 ? '+' : ''}${innate.stability}`));
      attachTooltip(row, { type: 'innate', innate });
      dom.innatesList.appendChild(row);
    }
  }

  // ----- right: the bestiary -----
  // Battle: one live card per enemy (click designates, agency-off gating is
  // the engine's). Manage/reward: the incoming wave's preview roster from the
  // snapshot's wavePreview. Run end: a short companion to the overlay.

  function renderBestiary() {
    const s = snapshot;
    const list = dom.foeList;
    list.replaceChildren();
    if (s.phase === 'battle' && s.battle) {
      dom.foeTitle.textContent = 'Bestiary';
      for (const enemy of s.battle.enemies) {
        list.appendChild(foeCard(enemy, s.battle.designated === enemy.id, true));
      }
      return;
    }
    if ((s.phase === 'manage' || s.phase === 'reward') && s.wavePreview) {
      dom.foeTitle.textContent = `Incoming — Wave ${s.wavePreviewFor ?? s.wave}`;
      for (const foe of s.wavePreview) list.appendChild(foeCard(foe, false, false));
      return;
    }
    dom.foeTitle.textContent = 'Bestiary';
    list.appendChild(el('div', 'foe-empty',
      s.phase === 'runEnd' ? 'The run ends here — no formation stands against you.' : 'the stage is quiet'));
  }

  function resistSummary(resistances) {
    if (!resistances) return 'neutral';
    const parts = [];
    for (const [type, resp] of Object.entries(resistances)) {
      if (!resp) continue;
      if (resp.kind === 'immune') parts.push(`${abbr(type)} imm`);
      else if (resp.amount) parts.push(`${abbr(type)} ${resp.amount > 0 ? '+' : ''}${resp.amount}`);
    }
    return parts.length ? parts.join(' · ') : 'neutral';
  }

  function abbr(type) {
    return { physical: 'phy', solar: 'sol', lunar: 'lun', poison: 'poi' }[type] || type;
  }

  function foeCard(foe, designated, live) {
    const fallen = live && foe.health && foe.health.current <= 0;
    const card = el('div', 'foe-card' + (designated ? ' designated' : '') + (fallen ? ' fallen' : ''));
    const head = el('div', 'foe-head');
    head.appendChild(el('span', 'foe-name', foe.name));
    if (foe.innatePoison) head.appendChild(el('span', 'foe-poison', '☠ venom'));
    if (designated) head.appendChild(el('span', 'foe-mark', '➤ designated'));
    const essence = foe.essence;
    if (essence) {
      head.appendChild(el('span', 'foe-essence', `☀${essence.solar} ☾${essence.lunar}`));
    }
    card.appendChild(head);
    if (live && foe.health) {
      const bar = el('div', 'foe-bar');
      const fill = el('div', 'foe-bar-fill');
      fill.style.width = `${Math.max(0, foe.health.current / foe.health.max) * 100}%`;
      bar.appendChild(fill);
      card.appendChild(bar);
      card.appendChild(el('div', 'foe-hp-text', `hp ${Math.max(0, foe.health.current)}/${foe.health.max}`));
    } else if (foe.health !== undefined) {
      card.appendChild(el('div', 'foe-hp-text', `hp ${foe.health}`));
    }
    // Shield bars: the same visual language as the HP bar, numbers kept.
    // Live foes carry {current, max}; preview rows carry plain maxima.
    const shields = el('div', 'foe-shields');
    if (foe.physicalShield !== undefined) {
      shields.appendChild(shieldBar('phy', foe.physicalShield, 'sb-phy'));
    }
    if (foe.magicalShield !== undefined) {
      shields.appendChild(shieldBar('mag', foe.magicalShield, 'sb-mag'));
    }
    if (shields.childElementCount) card.appendChild(shields);
    // Attacks: the damage type named in full, in the type's color — the
    // wave generator gives every enemy a single physical strike today, so
    // the display states that honestly instead of implying variety.
    for (const attack of foe.attacks || []) {
      const row = el('div', 'foe-attack');
      const color = TYPE_DOT[attack.damageType] || '#e8e4c8';
      const type = el('span', 'foe-attack-type', TYPE_FULL[attack.damageType] || attack.damageType);
      type.style.color = color;
      row.appendChild(type);
      row.appendChild(el('span', 'foe-attack-potency', String(attack.potency)));
      card.appendChild(row);
    }
    const res = resistSummary(foe.resistances);
    card.appendChild(el('div', 'foe-res', res === 'neutral' ? 'res: neutral' : `res: ${res}`));
    if (live) {
      card.addEventListener('click', () => act(game.designate(foe.id)));
    }
    return card;
  }

  function shieldBar(label, value, colorClass) {
    const row = el('div', 'foe-shield-row');
    row.appendChild(el('span', 'foe-shield-label', label));
    const bar = el('div', 'foe-bar foe-shield-bar ' + colorClass);
    const fill = el('div', 'foe-bar-fill');
    const current = typeof value === 'number' ? value : value.current;
    const max = typeof value === 'number' ? value : value.max;
    fill.style.width = `${max > 0 ? (Math.max(0, current) / max) * 100 : 0}%`;
    bar.appendChild(fill);
    row.appendChild(bar);
    row.appendChild(el('span', 'foe-shield-num', `${Math.max(0, current)}/${max}`));
    return row;
  }

  // ----- right: the player block above the bestiary -----
  // Live combatant values during battle; run health plus the starting shields
  // (with a rebuild hint) between fights.

  function renderPlayerBlock() {
    const block = dom.playerBlock;
    block.replaceChildren();
    block.appendChild(el('div', 'pb-name', 'You'));
    const live = snapshot.battle && snapshot.battle.player;
    if (live && live.health) {
      block.appendChild(pbBar('hp', live.health.current, live.health.max, 'pb-hp'));
      if (live.physicalShield) block.appendChild(pbBar('phy', live.physicalShield.current, live.physicalShield.max, 'pb-phy'));
      if (live.magicalShield) block.appendChild(pbBar('mag', live.magicalShield.current, live.magicalShield.max, 'pb-mag'));
      return;
    }
    block.appendChild(pbBar('hp', snapshot.health ?? 0, snapshot.maxHealth ?? 60, 'pb-hp'));
    // The starting shields (run.rs START_*_SHIELD); every fight rebuilds them.
    block.appendChild(pbBar('phy', 6, 6, 'pb-phy'));
    block.appendChild(pbBar('mag', 6, 6, 'pb-mag'));
    block.appendChild(el('div', 'pb-hint', 'shields rebuild each fight'));
  }

  function pbBar(label, current, max, colorClass) {
    const row = el('div', 'pb-row');
    row.appendChild(el('span', 'pb-label', label));
    const bar = el('div', 'pb-bar ' + colorClass);
    const fill = el('div', 'pb-bar-fill');
    fill.style.width = `${max > 0 ? Math.max(0, Math.min(1, current / max)) * 100 : 0}%`;
    bar.appendChild(fill);
    row.appendChild(bar);
    row.appendChild(el('span', 'pb-num', `${Math.max(0, current)}/${max}`));
    return row;
  }

  // ----- hover relations: placement, set, affected stats, replacee chip -----

  // Effect → character-sheet row mapping. Effects with no sheet row
  // (applyPoison, grantAttack, purify, rebuildShield, resist) highlight
  // nothing; the weight row lights for every item (weight is intrinsic and
  // energyModifier folds into the same load readout).
  //   potency        → strike preview      critChance   → crit
  //   critDamage     → crit damage         dodge        → dodge
  //   counterChance  → counter             stunChance   → stun
  //   luck           → luck                stability    → stability
  const EFFECT_TO_SHEET_ROW = {
    potency: 'strike',
    critChance: 'crit',
    critDamage: 'crit-damage',
    dodge: 'dodge',
    counterChance: 'counter',
    stunChance: 'stun',
    luck: 'luck',
    stability: 'stability',
  };

  const CHANCE_EFFECT_ROW = {
    critChance: 'crit', critDamage: 'crit damage', dodge: 'dodge',
    counterChance: 'counter', stunChance: 'stun', luck: 'luck',
  };

  function highlightRelations(item) {
    if (!item || drag.active) return;
    // Placement: every doll cell of the item's slot type (slotless carried
    // items have no doll placement, so nothing lights).
    if (item.slot) {
      for (const cell of document.querySelectorAll('.doll-slot')) {
        if (cell.dataset.slot === item.slot) cell.classList.add('hl-placement');
      }
    }
    // Set: the row for the set this item belongs to, when one exists — "this
    // is the set you're building".
    if (item.set && item.set.id) {
      for (const row of document.querySelectorAll('.set-row')) {
        if (row.dataset.setId === item.set.id) row.classList.add('hl-set');
      }
    }
    // Affected stats: the mapped sheet rows.
    const keys = new Set(['weight']);
    for (const effect of item.effects || []) {
      const row = EFFECT_TO_SHEET_ROW[effect.kind];
      if (row) keys.add(row);
    }
    for (const row of document.querySelectorAll('.sheet-row')) {
      if (row.dataset.sheetRow && keys.has(row.dataset.sheetRow)) row.classList.add('hl-stat');
    }
  }

  function clearRelations() {
    for (const node of document.querySelectorAll('.hl-placement, .hl-set, .hl-stat')) {
      node.classList.remove('hl-placement', 'hl-set', 'hl-stat');
    }
  }

  // The replacee chip: hovering a pack item (or a reward-card item) whose
  // slot matches an EQUIPPED item shows what that item would replace, with
  // per-stat better/worse arrows — no holistic verdict (the game has no
  // item-score heuristic).
  function statProfile(item) {
    const profile = {
      weight: item.weight ?? 0,
      condition: item.condition ?? 0,
      potency: 0,
      stability: 0,
      resists: {},
      chances: {},
    };
    for (const effect of item.effects || []) {
      if (effect.kind === 'potency') profile.potency += effect.amount;
      else if (effect.kind === 'stability') profile.stability += effect.amount;
      else if (effect.kind === 'resist') {
        profile.resists[effect.damageType] = (profile.resists[effect.damageType] || 0) + effect.amount;
      } else if (CHANCE_EFFECT_ROW[effect.kind]) {
        const label = CHANCE_EFFECT_ROW[effect.kind];
        profile.chances[label] = (profile.chances[label] || 0) + effect.amount;
      }
    }
    return profile;
  }

  // [label, hoveredValue, replaceeValue, higherIsBetter] — weight inverts.
  function comparisonRows(hovered, replacee) {
    const a = statProfile(hovered);
    const b = statProfile(replacee);
    const rows = [
      ['weight', a.weight, b.weight, false],
      ['condition', a.condition, b.condition, true],
      ['potency', a.potency, b.potency, true],
    ];
    if (a.stability || b.stability) rows.push(['stability', a.stability, b.stability, true]);
    const resistTypes = new Set([...Object.keys(a.resists), ...Object.keys(b.resists)]);
    for (const type of resistTypes) {
      rows.push([`${abbr(type)} res`, a.resists[type] || 0, b.resists[type] || 0, true]);
    }
    const chanceLabels = new Set([...Object.keys(a.chances), ...Object.keys(b.chances)]);
    for (const label of chanceLabels) {
      rows.push([label, a.chances[label] || 0, b.chances[label] || 0, true]);
    }
    return rows;
  }

  function showReplaceChip(item, rect) {
    const chip = dom.replaceChip;
    if (!item || !item.slot || drag.active) {
      hideReplaceChip();
      return;
    }
    // Hand-slot items compare against the occupied hand cells they could
    // take; single-capacity slots have at most one replacee.
    const replacees = snapshot.loadout.filter((other) => other.slot === item.slot);
    if (replacees.length === 0) {
      hideReplaceChip();
      return;
    }
    chip.replaceChildren();
    chip.className = 'replace-chip' + (item.rarity ? ' tier-' + item.rarity : '');
    for (const replacee of replacees) {
      const block = el('div', 'chip-block');
      block.appendChild(el('div', 'chip-replacee', 'would replace'));
      const nameRow = el('div', 'chip-name-row');
      nameRow.appendChild(el('span', 'chip-replacee-name', replacee.name));
      if (replacee.rarity) {
        nameRow.appendChild(el('span', 'compare-tier ' + (RARITY_TIER_CLASS[replacee.rarity] || ''),
          ` ${RARITY_LABEL[replacee.rarity] || replacee.rarity}`));
      }
      block.appendChild(nameRow);
      for (const [label, av, bv, higherBetter] of comparisonRows(item, replacee)) {
        const row = el('div', 'chip-row');
        row.appendChild(el('span', 'chip-stat', label));
        row.appendChild(el('span', 'chip-value', `${av} vs ${bv} `));
        let cls = 'chip-arrow equal';
        let mark = '=';
        if (av !== bv) {
          const better = higherBetter ? av > bv : av < bv;
          cls = better ? 'chip-arrow better' : 'chip-arrow worse';
          mark = better ? '▲' : '▼';
        }
        row.appendChild(el('span', cls, mark));
        block.appendChild(row);
      }
      chip.appendChild(block);
    }
    chip.hidden = false;
    // Adjacent placement: right of the anchor, flipping left near the edge.
    const chipRect = chip.getBoundingClientRect();
    let x = rect.right + 8;
    if (x + chipRect.width > window.innerWidth - 8) x = Math.max(8, rect.left - chipRect.width - 8);
    const y = Math.min(Math.max(8, rect.top), Math.max(8, window.innerHeight - chipRect.height - 8));
    chip.style.left = `${x}px`;
    chip.style.top = `${y}px`;
  }

  function hideReplaceChip() {
    dom.replaceChip.hidden = true;
  }

  // ----- item interaction: drag & drop + click-select fallback -----

  function attachItemHandlers(slot, item) {
    attachTooltip(slot, { type: 'item', item });
    // Hover relations: placement/set/stat highlights for any item slot; the
    // replacee chip only for PACK items (an equipped item replaces nothing).
    slot.addEventListener('pointerenter', () => {
      highlightRelations(item);
      if (slot.dataset.kind === 'pack') {
        showReplaceChip(item, slot.getBoundingClientRect());
      }
    });
    slot.addEventListener('pointerleave', () => {
      clearRelations();
      hideReplaceChip();
    });
    slot.addEventListener('pointerdown', (event) => {
      // Drags work in manage AND reward: a blocked reward is made room for
      // by dragging things to the trash.
      if (snapshot.phase !== 'manage' && snapshot.phase !== 'reward') return;
      event.preventDefault();
      // Capture can throw on a detached node (a re-render between hover and
      // press); the drag simply does not start — never an uncaught throw.
      try {
        slot.setPointerCapture(event.pointerId);
      } catch {
        return;
      }
      const startX = event.clientX;
      const startY = event.clientY;
      let moved = false;
      const onMove = (moveEvent) => {
        if (!moved && Math.hypot(moveEvent.clientX - startX, moveEvent.clientY - startY) > 5) {
          moved = true;
          beginDrag(slot.dataset.kind, Number(slot.dataset.index), item);
        }
        if (moved) moveDrag(moveEvent);
      };
      const onUp = (upEvent) => {
        slot.removeEventListener('pointermove', onMove);
        slot.removeEventListener('pointerup', onUp);
        slot.removeEventListener('pointercancel', onUp);
        if (!moved) {
          clickSelect(slot.dataset.kind, Number(slot.dataset.index), item);
        } else if (upEvent.type === 'pointercancel') {
          // A cancel ABORTS the drag — it must never complete a drop.
          abortDrag();
        } else {
          endDrag(upEvent);
        }
      };
      slot.addEventListener('pointermove', onMove);
      slot.addEventListener('pointerup', onUp);
      slot.addEventListener('pointercancel', onUp);
    });
  }

  function clickSelect(kind, index, item) {
    if (snapshot.phase === 'battle') {
      // In battle the pack fires carried items; the doll is view-only.
      if (kind === 'pack') act(game.firePackItem(index));
      return;
    }
    if (snapshot.phase === 'reward') {
      // Reward phase: selection exists only to feed the trash paths.
      const selectedReward = drag.selected;
      if (selectedReward && selectedReward.kind === kind && selectedReward.index === index) {
        drag.selected = null;
        render();
        return;
      }
      if (item) {
        drag.selected = { kind, index, item };
        render();
        showBanner(`${item.name} selected — drag it to the trash to make room`);
      }
      return;
    }
    const selected = drag.selected;
    // Click-select → click-target: a selected item drops onto the clicked zone.
    // An occupied target flip-flops the two items (the engine's swap rule);
    // an empty target is the plain equip/move path.
    if (selected) {
      if (selected.kind === 'pack' && kind === 'loadout') {
        drag.selected = null;
        if (item) swapItems({ zone: 'pack', index: selected.index }, { zone: 'loadout', index });
        else equipOrReject(selected.index);
        render();
        return;
      }
      if (selected.kind === 'loadout' && kind === 'pack') {
        drag.selected = null;
        if (item) swapItems({ zone: 'loadout', index: selected.index }, { zone: 'pack', index });
        else unequipOrReject(selected.index);
        render();
        return;
      }
    }
    if (!item) {
      drag.selected = null;
      render();
      return;
    }
    if (selected && selected.kind === kind && selected.index === index) {
      drag.selected = null;
      render();
      return;
    }
    drag.selected = { kind, index, item };
    render();
    showBanner(`${item.name} selected — click a ${kind === 'pack' ? 'doll slot' : 'pack slot'} to move it`);
  }

  function equipOrReject(packIndex) {
    const result = game.equipFromPack(packIndex);
    if (!result.ok) showBanner(result.message);
    else act(result);
  }

  function unequipOrReject(loadoutIndex) {
    const result = game.unequipToPack(loadoutIndex);
    if (!result.ok) showBanner(result.message);
    else act(result);
  }

  // The drag-and-drop flip-flop seam: the engine's rules decide, and its
  // refusal reason banners (builds without swap banner the gap).
  function swapItems(from, to) {
    if (typeof game.swap !== 'function') {
      showBanner('this engine build has no swap action — the items stay');
      return;
    }
    const result = game.swap(from, to);
    if (!result.ok) showBanner(result.message);
    else act(result);
  }

  function beginDrag(kind, index, item) {
    drag.active = true;
    drag.source = { kind, index, item };
    drag.selected = null;
    // Pointer capture swallows the pointerleave that would normally clear
    // hover UI, so drag start clears it explicitly — the plain tooltip and
    // the replacee chip stay hidden for the whole drag.
    hideTooltipNow();
    hideReplaceChip();
    clearRelations();
    dom.dragGhost.replaceChildren(itemIcon(item, 40));
    dom.dragGhost.hidden = false;
    highlightDropZones(item, kind);
  }

  function moveDrag(event) {
    dom.dragGhost.style.left = `${event.clientX + 12}px`;
    dom.dragGhost.style.top = `${event.clientY + 12}px`;
    updateComparePopup(event);
  }

  // Drag-over comparison: hovering an occupied slot pops a side-by-side of
  // the dragged item and the one under the cursor.
  function updateComparePopup(event) {
    if (!drag.source) return;
    const under = document.elementFromPoint(event.clientX, event.clientY);
    const slot = under && under.closest ? under.closest('.slot') : null;
    const sourceItem = drag.source.item;
    const targetItem = slot && slot._tipData && slot._tipData.item;
    if (!slot || !targetItem || targetItem === sourceItem) {
      hideComparePopup();
      return;
    }
    showComparePopup(sourceItem, targetItem, event.clientX, event.clientY);
  }

  function hideComparePopup() {
    dom.comparePopup.hidden = true;
  }

  function showComparePopup(a, b, x, y) {
    const pop = dom.comparePopup;
    pop.replaceChildren();
    pop.appendChild(compareColumn(a, 'dragging'));
    pop.appendChild(compareColumn(b, 'under cursor'));
    pop.hidden = false;
    const rect = pop.getBoundingClientRect();
    pop.style.left = `${Math.min(x + 16, window.innerWidth - rect.width - 8)}px`;
    pop.style.top = `${Math.min(y + 16, window.innerHeight - rect.height - 8)}px`;
  }

  function compareColumn(item, role) {
    const col = el('div', 'compare-col');
    col.appendChild(el('div', 'compare-role', role));
    col.appendChild(el('div', 'compare-name', item.name));
    if (item.rarity) {
      col.appendChild(el('div', 'compare-tier ' + (RARITY_TIER_CLASS[item.rarity] || ''),
        RARITY_LABEL[item.rarity] || item.rarity));
    }
    for (const effect of item.effects || []) {
      col.appendChild(el('div', 'compare-effect',
        EFFECT_TEXT[effect.kind] ? EFFECT_TEXT[effect.kind](effect) : effect.kind));
    }
    col.appendChild(el('div', 'compare-meta', `wt ${item.weight} · condition ${item.condition}`));
    if (item.set) col.appendChild(el('div', 'compare-set', item.set.name));
    return col;
  }

  function endDrag(event) {
    drag.active = false;
    dom.dragGhost.hidden = true;
    hideComparePopup();
    hideReplaceChip();
    clearRelations();
    clearDropHighlights();
    const target = document.elementFromPoint(event.clientX, event.clientY);
    const source = drag.source;
    drag.source = null;
    if (target && target.closest && target.closest('#trash-zone')) {
      discardItem(source);
      return;
    }
    const slot = target && target.closest ? target.closest('.slot') : null;
    if (!slot) {
      render();
      return;
    }
    const zone = slot.dataset.zone;
    const occupied = slot.dataset.index !== undefined;
    const sourceZone = source.kind === 'pack' ? 'pack' : 'loadout';
    const targetZone = zone === 'doll' ? 'loadout' : 'pack';
    if (occupied) {
      // Flip-flop: the engine's swap rule decides, and its refusal banners.
      swapItems({ zone: sourceZone, index: source.index }, { zone: targetZone, index: Number(slot.dataset.index) });
      return;
    }
    if (source.kind === 'pack' && zone === 'doll') {
      const result = game.equipFromPack(source.index);
      if (!result.ok) rejectSlot(slot, result.message);
      else act(result);
    } else if (source.kind === 'loadout' && zone === 'pack') {
      const result = game.unequipToPack(source.index);
      if (!result.ok) rejectSlot(slot, result.message);
      else act(result);
    } else {
      showBanner('that drop does not fit — items move between pack and doll');
      render();
    }
  }

  function highlightDropZones(item, kind) {
    // Mark every doll slot: matching ones glow green, the rest dim.
    for (const slot of document.querySelectorAll('.doll-slot')) {
      const matches = item.slot &&
        slot.querySelector('.slot-label').textContent.toLowerCase() === item.slot;
      slot.classList.add(matches ? 'drop-ok' : 'drop-dim');
    }
    if (kind === 'loadout') {
      for (const slot of document.querySelectorAll('.pack-slot')) {
        slot.classList.add('drop-ok');
      }
    }
    // The trash accepts any dragged item.
    dom.trashZone.classList.add('drop-ok');
  }

  function clearDropHighlights() {
    for (const slot of document.querySelectorAll('.slot')) {
      slot.classList.remove('drop-ok', 'drop-dim');
    }
    dom.trashZone.classList.remove('drop-ok');
  }

  function rejectSlot(slot, message) {
    slot.classList.add('reject');
    setTimeout(() => slot.classList.remove('reject'), 450);
    showBanner(message);
  }

  // ----- action bar (phase-specific controls) -----

  function renderActionBar() {
    const bar = dom.actionBar;
    bar.replaceChildren();
    const s = snapshot;
    if (s.phase === 'manage') {
      // Start Battle lives in the manage briefing's giant centered button;
      // the bar keeps the setting and the affordance hints.
      bar.appendChild(button('', s.autobattle ? 'Autobattle: ON' : 'Autobattle: OFF', () => act(game.toggleAutobattle())));
      bar.appendChild(el('span', 'hint', 'drag items between pack and doll · click a potion to drink'));
    } else if (s.phase === 'battle') {
      const stepping = s.battle && s.battle.stepping;
      if (stepping) {
        bar.appendChild(el('span', 'round-label', `Round ${s.battle.round} — blows exchange…`));
      } else if (s.autobattle) {
        bar.appendChild(el('span', 'round-label', 'between rounds — click a belt potion to queue it'));
      } else {
        bar.appendChild(button('primary', '▶ Resolve Round', resolveRound));
        bar.appendChild(el('span', 'hint', 'click an enemy to designate · click a potion to drink · click a pack item to fire'));
      }
      // No retreat button here: the HUD chip is the stable home (it never
      // moves with the bar's content).
    }
  }

  // ----- battle log -----

  function renderLog() {
    if (dom.logPanel.classList.contains('hidden')) return;
    const lines = [];
    for (const round of snapshot.log) {
      lines.push(el('div', 'log-round', `— Round ${round.round} —`));
      for (const strike of round.strikes) {
        if (strike.damageType === 'death') {
          lines.push(el('div', 'log-death', `${name(strike.target)} falls`));
          continue;
        }
        const absorbed = strike.damage.shield > 0 ? ` (${strike.damage.shield} absorbed)` : '';
        const crit = strike.crit ? ' ✦CRIT' : '';
        lines.push(el('div', 'log-strike',
          `${name(strike.source)} hits ${name(strike.target)} — ${strike.damage.power} ${strike.damageType}${crit}${absorbed}`));
      }
      for (const dodge of round.dodges) {
        lines.push(el('div', 'log-dodge', `${name(dodge.attacker)}'s strike misses ${name(dodge.victim)}`));
      }
      for (const stun of round.stuns) {
        lines.push(el('div', 'log-stun', `${name(stun.target)} is stunned`));
      }
    }
    if (lines.length === 0) lines.push(el('div', 'log-dim', 'the log fills as rounds resolve'));
    dom.log.replaceChildren(...lines.slice(-40));
    dom.log.scrollTop = dom.log.scrollHeight;
  }

  function name(source) {
    return source === 'player' ? 'You' : source;
  }

  // ----- overlays: rewards and run end -----

  function renderOverlays() {
    const s = snapshot;
    const showReward = s.phase === 'reward' && s.offers;
    dom.rewardOverlay.classList.toggle('hidden', !showReward);
    if (showReward) {
      const key = `reward-${s.wave}`;
      if (lastOffersKey !== key) {
        lastOffersKey = key;
        buildRewardCards();
      }
    } else {
      lastOffersKey = null;
    }
    const showEnd = s.phase === 'runEnd';
    dom.runendOverlay.classList.toggle('hidden', !showEnd);
    if (showEnd && dom.runendOverlay.childElementCount === 0) buildRunEnd();
    if (!showEnd) dom.runendOverlay.replaceChildren();
  }

  function buildRewardCards() {
    const wrap = dom.rewardOverlay;
    wrap.replaceChildren();
    wrap.appendChild(el('div', 'reward-title', `Wave ${snapshot.wave} cleared — choose a reward`));
    const row = el('div', 'reward-row');
    snapshot.offers.forEach((offer, index) => {
      const rarity = offer.rarity === null ? 'innate' : offer.rarity;
      const card = el('button', `reward-card rarity-${rarity}`);
      card.type = 'button';
      card.style.animationDelay = `${index * 140}ms`;
      card.appendChild(el('div', 'card-tier', RARITY_LABEL[offer.rarity === null ? 'null' : offer.rarity]));
      card.appendChild(el('div', 'card-name', offer.name));
      card.appendChild(el('div', 'card-blurb', offer.blurb));
      if (offer.reward.kind === 'item') {
        const item = offer.reward.item;
        // Hover relations on the card: placement/set/stat highlights plus the
        // replacee chip against the equipped item it would take.
        card.addEventListener('pointerenter', () => {
          highlightRelations(item);
          showReplaceChip(item, card.getBoundingClientRect());
        });
        card.addEventListener('pointerleave', () => {
          clearRelations();
          hideReplaceChip();
        });
        // The per-item glyph (art-lane sprite, archetype fallback), as the
        // potion cards already do.
        card.appendChild(itemIcon(item, 40));
        card.appendChild(el('div', 'card-meta', `${item.slot || 'carried'} · ${item.archetype} · wt ${item.weight}`));
        for (const effect of item.effects) {
          card.appendChild(el('div', 'card-effect', EFFECT_TEXT[effect.kind] ? EFFECT_TEXT[effect.kind](effect) : effect.kind));
        }
        if (item.set) {
          // Progress context from the engine's set fold when present; the
          // bare set name otherwise.
          const progress = Array.isArray(snapshot.sets)
            && snapshot.sets.find((row) => row.id === item.set.id);
          card.appendChild(el('div', 'card-set', progress
            ? `${item.set.name} — ${progress.equipped}/${progress.total} equipped`
            : `set: ${item.set.name}`));
        }
      } else if (offer.reward.kind === 'potion') {
        card.appendChild(icon(POTION_ICON[offer.reward.id], 34));
      } else {
        const innate = offer.reward.innate;
        card.appendChild(el('div', 'card-meta', `+${innate.potencyPermilles}‰ potency · stab ${innate.stability}`));
      }
      card.addEventListener('click', () => act(game.chooseReward(index)));
      row.appendChild(card);
    });
    wrap.appendChild(row);
    // The pressure valve: skipping forfeits the offer, the wave still
    // advances. A build without skipReward banners the gap.
    wrap.appendChild(button('skip-reward', 'Skip reward — leave it behind', () => {
      if (typeof game.skipReward === 'function') act(game.skipReward());
      else showBanner('this engine build has no skip — the offer stays');
    }));
  }

  function buildRunEnd() {
    const wrap = dom.runendOverlay;
    wrap.replaceChildren();
    wrap.appendChild(el('div', 'end-title', 'The run ends here'));
    wrap.appendChild(el('div', 'end-sub', `You fell on wave ${snapshot.wave}. The waves cleared are the score.`));
    const list = el('div', 'end-acquired');
    if (snapshot.acquired.length === 0) {
      list.appendChild(el('div', 'end-line dim', '(nothing acquired)'));
    }
    for (const acquired of snapshot.acquired) {
      list.appendChild(el('div', 'end-line', acquired));
    }
    wrap.appendChild(list);
    wrap.appendChild(el('div', 'end-stats',
      `essence ☀${snapshot.solar ?? 0} ☾${snapshot.lunar ?? 0} · health ${snapshot.health ?? 0}/${snapshot.maxHealth ?? 60}`));
    wrap.appendChild(button('primary', 'New Run', () => act(game.newRun())));
  }

  // ----- tooltips -----

  let tooltipTarget = null;

  document.addEventListener('pointerover', (event) => {
    // While a drag is active the plain tooltip never shows (pointer capture
    // retargets events, so the usual leave-to-hide path cannot run).
    if (drag.active) {
      if (!dom.tooltip.hidden) hideTooltipNow();
      return;
    }
    const node = event.target.closest ? event.target.closest('[data-tooltip]') : null;
    if (!node) {
      if (tooltipTarget) {
        dom.tooltip.hidden = true;
        tooltipTarget = null;
      }
      return;
    }
    if (node === tooltipTarget) return;
    tooltipTarget = node;
    buildTooltip(node);
  });

  document.addEventListener('pointermove', (event) => {
    if (!tooltipTarget) return;
    positionTooltip(event.clientX, event.clientY);
  });

  function attachTooltip(node, data) {
    node.dataset.tooltip = '1';
    node._tipData = data;
  }

  function buildTooltip(node) {
    const data = node._tipData;
    if (!data) return;
    const tip = dom.tooltip;
    tip.replaceChildren();
    // Non-item tooltips keep the default gold border.
    tip.style.borderColor = '';
    if (data.type === 'item') {
      const item = data.item;
      // The tooltip border carries the item's rarity; absent rarity (old
      // engine builds) keeps the default gold border.
      tip.style.borderColor = RARITY_BORDER[item.rarity] || '';
      tip.appendChild(el('div', 'tip-name', item.name));
      if (item.rarity) {
        tip.appendChild(el('div', 'tip-tier ' + (RARITY_TIER_CLASS[item.rarity] || ''),
          RARITY_LABEL[item.rarity] || item.rarity));
      }
      tip.appendChild(el('div', 'tip-blurb', item.blurb));
      tip.appendChild(el('div', 'tip-meta',
        `${item.slot || 'carried'} · ${item.archetype} · wt ${item.weight} · condition ${item.condition}${item.twoHanded ? ' · 2-handed' : ''}`));
      for (const effect of item.effects) {
        tip.appendChild(el('div', 'tip-effect', EFFECT_TEXT[effect.kind] ? EFFECT_TEXT[effect.kind](effect) : effect.kind));
      }
      if (item.set) {
        tip.appendChild(el('div', 'tip-set', `set: ${item.set.name} (${item.set.threshold}) — ${item.set.bonusName}`));
      }
    } else if (data.type === 'potion') {
      tip.appendChild(el('div', 'tip-name', data.potion.name));
      tip.appendChild(el('div', 'tip-blurb', data.potion.blurb));
      tip.appendChild(el('div', 'tip-meta', snapshot.phase === 'battle'
        ? (snapshot.autobattle ? 'click to queue — applies next turn' : 'click to drink now')
        : 'click to drink'));
    } else {
      tip.appendChild(el('div', 'tip-name', data.innate.name));
      tip.appendChild(el('div', 'tip-blurb', data.innate.blurb));
      tip.appendChild(el('div', 'tip-meta', `+${data.innate.potencyPermilles}‰ potency · stability ${data.innate.stability}`));
    }
    tip.hidden = false;
  }

  function positionTooltip(x, y) {
    const tip = dom.tooltip;
    const rect = tip.getBoundingClientRect();
    tip.style.left = `${Math.min(x + 14, window.innerWidth - rect.width - 8)}px`;
    tip.style.top = `${Math.min(y + 14, window.innerHeight - rect.height - 8)}px`;
  }

  // ===== go =====

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', boot);
  } else {
    boot();
  }
})();