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

  const TYPE_DOT = { physical: '#e8e4c8', solar: '#e6b450', lunar: '#a98ae0', poison: '#77c85a' };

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
    game.subscribe((next) => {
      snapshot = next;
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
      'sets-section']) {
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
    window.addEventListener('resize', () => scene.resize());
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
    if (prevPhase === 'reward' && snapshot.phase === 'manage') {
      manageAttention = true;
      showPrepareInterstitial();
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
    renderLog();
    renderOverlays();
    // The trash is a manage-phase affordance only.
    dom.trashZone.classList.toggle('hidden', snapshot.phase !== 'manage');
    if (prevPhase !== 'battle' && snapshot.phase === 'battle') {
      scene.clearUnits();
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
      ['strike preview', `${s.strikePreview ?? 0}`],
      ...(s.potencyBuff > 0 ? [['potency buff', `+${s.potencyBuff}‰ readied`]] : []),
    ]));
    sheet.appendChild(sheetGroup('Chances', [
      ['crit', `${chances.crit ?? 0}‰`],
      ['crit damage', `${chances.critDamage ?? 0}‰`],
      ['dodge', `${chances.dodge ?? 0}‰`],
      ['counter', `${chances.counter ?? 0}‰`],
      ['stun', `${chances.stun ?? 0}‰`],
      ['luck', `${chances.luck ?? 0}‰`],
    ]));
    const solar = s.solar ?? 0;
    const lunar = s.lunar ?? 0;
    const state = s.state || { kind: 'blank' };
    sheet.appendChild(sheetGroup('Energy & Stability', [
      ['solar', `${solar}`],
      ['lunar', `${lunar}`],
      ['signature', `${solar + lunar}`],
      ['state', `${stateLabel(state)} — ${stateMeaning(state)}`],
      ['stability', s.effectiveStability !== s.stability
        ? `${s.stability} → ${s.effectiveStability}` : `${s.stability}`],
    ]));
    sheet.appendChild(sheetGroup('Load', [
      ['weight', `${s.weight ? s.weight.carried : 0}/${s.weight ? s.weight.capacity : 0}`],
    ]));
  }

  function sheetGroup(header, rows) {
    const group = el('div', 'sheet-group');
    group.appendChild(el('div', 'sheet-header', header));
    for (const [label, value] of rows) {
      const row = el('div', 'sheet-row');
      row.appendChild(el('span', 'sheet-label', label));
      row.appendChild(el('span', 'sheet-value', value));
      group.appendChild(row);
    }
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
    for (const attack of foe.attacks || []) {
      const row = el('div', 'foe-attack');
      const dot = el('span', 'foe-dot');
      dot.style.background = TYPE_DOT[attack.damageType] || '#e8e4c8';
      row.appendChild(dot);
      row.appendChild(el('span', '', `${abbr(attack.damageType)} ${attack.potency}`));
      card.appendChild(row);
    }
    card.appendChild(el('div', 'foe-res', resistSummary(foe.resistances)));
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

  // ----- item interaction: drag & drop + click-select fallback -----

  function attachItemHandlers(slot, item) {
    attachTooltip(slot, { type: 'item', item });
    slot.addEventListener('pointerdown', (event) => {
      if (snapshot.phase !== 'manage') return;
      event.preventDefault();
      slot.setPointerCapture(event.pointerId);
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
        if (moved) endDrag(upEvent);
        else clickSelect(slot.dataset.kind, Number(slot.dataset.index), item);
      };
      slot.addEventListener('pointermove', onMove);
      slot.addEventListener('pointerup', onUp);
      slot.addEventListener('pointercancel', onUp);
    });
  }

  function clickSelect(kind, index, item) {
    if (snapshot.phase !== 'manage') {
      // In battle the pack fires carried items; the doll is view-only.
      if (snapshot.phase === 'battle' && kind === 'pack') act(game.firePackItem(index));
      return;
    }
    const selected = drag.selected;
    // Click-select → click-target: a selected item drops onto the clicked zone.
    if (selected) {
      if (selected.kind === 'pack' && kind === 'loadout') {
        const result = game.equipFromPack(selected.index);
        drag.selected = null;
        if (!result.ok) showBanner(result.message);
        else act(result);
        render();
        return;
      }
      if (selected.kind === 'loadout' && kind === 'pack') {
        const result = game.unequipToPack(selected.index);
        drag.selected = null;
        if (!result.ok) showBanner(result.message);
        else act(result);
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

  function beginDrag(kind, index, item) {
    drag.active = true;
    drag.source = { kind, index, item };
    drag.selected = null;
    dom.dragGhost.replaceChildren(itemIcon(item, 40));
    dom.dragGhost.hidden = false;
    highlightDropZones(item, kind);
  }

  function moveDrag(event) {
    dom.dragGhost.style.left = `${event.clientX + 12}px`;
    dom.dragGhost.style.top = `${event.clientY + 12}px`;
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

  function endDrag(event) {
    drag.active = false;
    dom.dragGhost.hidden = true;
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
      const start = button('primary' + (manageAttention ? ' attention' : ''), '⚔ Start Battle', () => act(game.startBattle()));
      bar.appendChild(start);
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
      bar.appendChild(button('danger', s.retreatSpent ? 'Retreat (spent)' : 'Retreat', () => act(game.retreat())));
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