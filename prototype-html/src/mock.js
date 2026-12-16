// Scripted mock engine: the SAME API as CONTRACT.md's engine, so the UI runs
// standalone. Three waves: two victories with a reward between, then a defeat
// ending. The step machine replays a scripted exchange list per round.
'use strict';

(function () {
  const GAME = (window.GAME = window.GAME || {});

  const clone = (value) => JSON.parse(JSON.stringify(value));
  const PLAYER_SOURCE = 'player';

  // A minimal named set so the standalone demo shows the sets section: the
  // run starts with Iron Sword equipped and Ash Robe in the pack, so the row
  // reads 1/2 until the player equips the robe (then ACTIVE + affinity).
  const ASHFALL_PACT = {
    id: 'ashfall-pact',
    name: 'Ashfall Pact',
    threshold: 2,
    bonusName: 'Cinder Strength',
    bonusBlurb: '+100‰ attack potency',
    members: ['iron-sword', 'ash-robe'],
  };
  const SETS = { [ASHFALL_PACT.id]: ASHFALL_PACT };
  // The Item.set shape for a member of the demo set.
  const ashfallSet = () => ({
    id: ASHFALL_PACT.id,
    name: ASHFALL_PACT.name,
    threshold: ASHFALL_PACT.threshold,
    bonusName: ASHFALL_PACT.bonusName,
    bonusBlurb: ASHFALL_PACT.bonusBlurb,
  });

  // A second demo set on two reward items: the wave-1 card shows the bare
  // name (no equipped member yet — the fallback path), and equipping the fang
  // lights the row up.
  const VENOMSOAK_REGALIA = {
    id: 'venomsoak-regalia',
    name: 'Venomsoak Regalia',
    threshold: 2,
    bonusName: 'Bleed Out',
    bonusBlurb: '+150‰ attack potency',
    members: ['venomsoak-fang', 'deepsea-tome'],
  };
  SETS[VENOMSOAK_REGALIA.id] = VENOMSOAK_REGALIA;
  const venomsoakSet = () => ({
    id: VENOMSOAK_REGALIA.id,
    name: VENOMSOAK_REGALIA.name,
    threshold: VENOMSOAK_REGALIA.threshold,
    bonusName: VENOMSOAK_REGALIA.bonusName,
    bonusBlurb: VENOMSOAK_REGALIA.bonusBlurb,
  });

  // ===== catalog (a small subset, enough to demo equip/drag/tooltips) =====

  const ITEMS = {
    'iron-sword': {
      id: 'iron-sword',
      name: 'Iron Sword',
      blurb: 'crit chance +100‰',
      rarity: 'common',
      archetype: 'physical',
      slot: 'hand',
      twoHanded: true,
      condition: 100,
      weight: 3,
      energyModifier: 0,
      set: ashfallSet(),
      effects: [{ kind: 'critChance', amount: 100 }],
    },
    'amber-ring': {
      id: 'amber-ring',
      name: 'Amber Ring',
      blurb: 'attack potency +100‰',
      rarity: 'rare',
      archetype: 'artifact',
      slot: 'ring',
      twoHanded: false,
      condition: 100,
      weight: 2,
      energyModifier: 0,
      set: null,
      effects: [{ kind: 'potency', amount: 100 }],
    },
    'ash-robe': {
      id: 'ash-robe',
      name: 'Ash Robe',
      blurb: 'solar resistance +2',
      rarity: 'common',
      archetype: 'magic',
      slot: 'body',
      twoHanded: false,
      condition: 100,
      weight: 1,
      energyModifier: 0,
      set: ashfallSet(),
      effects: [{ kind: 'resist', damageType: 'solar', amount: 2 }],
    },
    'venomsoak-fang': {
      id: 'venomsoak-fang',
      name: 'Venomsoak Fang',
      blurb: 'poisons strikes, 2 per tick for 3 rounds',
      rarity: 'rare',
      archetype: 'artifact',
      slot: 'hand',
      twoHanded: false,
      condition: 100,
      weight: 2,
      energyModifier: 0,
      set: venomsoakSet(),
      effects: [{ kind: 'applyPoison', damagePerTick: 2, rounds: 3 }],
    },
    'moonveil-chime': {
      id: 'moonveil-chime',
      name: 'Moonveil Chime',
      blurb: 'lunar resistance +3',
      rarity: 'uncommon',
      archetype: 'magic',
      slot: 'necklace',
      twoHanded: false,
      condition: 100,
      weight: 1,
      energyModifier: 0,
      set: null,
      effects: [{ kind: 'resist', damageType: 'lunar', amount: 3 }],
    },
    'emberguard-circlet': {
      id: 'emberguard-circlet',
      name: 'Emberguard Circlet',
      blurb: 'physical resistance +3',
      rarity: 'common',
      archetype: 'physical',
      slot: 'helmet',
      twoHanded: false,
      condition: 100,
      weight: 3,
      energyModifier: 0,
      set: null,
      effects: [{ kind: 'resist', damageType: 'physical', amount: 3 }],
    },
    'deepsea-tome': {
      id: 'deepsea-tome',
      name: 'Deep Sea Tome',
      blurb: 'magical shield rebuild +4 on fire',
      rarity: 'uncommon',
      archetype: 'magic',
      slot: 'body',
      twoHanded: false,
      condition: 100,
      weight: 1,
      energyModifier: 0,
      set: venomsoakSet(),
      effects: [{ kind: 'rebuildShield', which: 'magical', amount: 4 }],
    },
  };

  const POTIONS = {
    healing: { id: 'healing', name: 'Healing Potion', blurb: 'restores 20 Health' },
    purifying: { id: 'purifying', name: 'Purifying Potion', blurb: 'cleanses corruption' },
    potency: { id: 'potency', name: 'Draught of Potency', blurb: '+20% attack potency, one battle' },
  };

  // ===== scripted waves (formations echo wave.rs's names and stat curve) =====

  const WAVES = {
    1: {
      outcome: 'victory',
      formation: [
        { name: 'Husk', health: 14 },
        { name: 'Wisp', health: 12 },
      ],
      rounds: [
        [
          { t: 'strike', from: PLAYER_SOURCE, to: 'Husk', type: 'physical', hp: 0, sh: 5 },
          { t: 'strike', from: 'Husk', to: PLAYER_SOURCE, type: 'physical', hp: 2, sh: 6 },
          { t: 'dodge', attacker: 'Wisp', victim: PLAYER_SOURCE },
        ],
        [
          { t: 'strike', from: PLAYER_SOURCE, to: 'Husk', type: 'physical', crit: true, hp: 14, sh: 3 },
          { t: 'strike', from: 'Wisp', to: PLAYER_SOURCE, type: 'lunar', hp: 4, sh: 2 },
          { t: 'strike', from: PLAYER_SOURCE, to: 'Wisp', type: 'physical', hp: 3, sh: 5 },
        ],
        [
          { t: 'stun', target: PLAYER_SOURCE },
          { t: 'strike', from: PLAYER_SOURCE, to: 'Wisp', type: 'physical', crit: true, hp: 9, sh: 3 },
        ],
      ],
    },
    2: {
      outcome: 'victory',
      formation: [
        { name: 'Snake', health: 16 },
        { name: 'Brute', health: 18 },
      ],
      rounds: [
        [
          { t: 'poison', source: PLAYER_SOURCE, target: 'Snake', per: 2, rounds: 3 },
          { t: 'strike', from: 'Snake', to: PLAYER_SOURCE, type: 'physical', hp: 2, sh: 6 },
          { t: 'dodge', attacker: PLAYER_SOURCE, victim: 'Brute' },
          { t: 'strike', from: 'Brute', to: PLAYER_SOURCE, type: 'physical', hp: 1, sh: 2 },
        ],
        [
          { t: 'poison', source: PLAYER_SOURCE, target: 'Snake', per: 2, rounds: 0, tick: true },
          { t: 'strike', from: PLAYER_SOURCE, to: 'Brute', type: 'physical', hp: 8, sh: 4 },
          { t: 'strike', from: 'Brute', to: PLAYER_SOURCE, type: 'physical', hp: 5, sh: 0 },
        ],
        [
          { t: 'poison', source: PLAYER_SOURCE, target: 'Snake', per: 2, rounds: 0, tick: true },
          { t: 'strike', from: PLAYER_SOURCE, to: 'Brute', type: 'physical', hp: 10, sh: 4 },
        ],
      ],
    },
    3: {
      outcome: 'defeat',
      formation: [
        { name: 'Gargoyle', health: 20 },
        { name: 'Reaver', health: 18 },
      ],
      rounds: [
        [
          { t: 'strike', from: 'Gargoyle', to: PLAYER_SOURCE, type: 'physical', hp: 6, sh: 8 },
          { t: 'strike', from: PLAYER_SOURCE, to: 'Gargoyle', type: 'physical', hp: 4, sh: 4 },
          { t: 'strike', from: 'Reaver', to: PLAYER_SOURCE, type: 'lunar', hp: 2, sh: 0 },
        ],
        [
          { t: 'strike', from: 'Reaver', to: PLAYER_SOURCE, type: 'physical', hp: 10, sh: 0 },
          { t: 'strike', from: PLAYER_SOURCE, to: 'Reaver', type: 'physical', crit: true, hp: 6, sh: 2 },
          { t: 'strike', from: 'Gargoyle', to: PLAYER_SOURCE, type: 'physical', hp: 12, sh: 0 },
        ],
        [
          { t: 'strike', from: 'Gargoyle', to: PLAYER_SOURCE, type: 'physical', hp: 16, sh: 0 },
        ],
      ],
    },
  };

  const OFFERS = {
    1: [
      {
        name: 'Emberguard Circlet',
        blurb: 'physical resistance +3',
        rarity: 'common',
        reward: { kind: 'item', item: ITEMS['emberguard-circlet'] },
      },
      {
        name: 'Moonveil Chime',
        blurb: 'lunar resistance +3',
        rarity: 'uncommon',
        reward: { kind: 'item', item: ITEMS['moonveil-chime'] },
      },
      {
        name: 'Venomsoak Fang',
        blurb: 'poisons strikes, 2 per tick for 3 rounds',
        rarity: 'rare',
        reward: { kind: 'item', item: ITEMS['venomsoak-fang'] },
      },
    ],
    2: [
      {
        name: 'Healing Potion',
        blurb: 'restores 20 Health',
        rarity: 'common',
        reward: { kind: 'potion', id: 'healing' },
      },
      {
        name: 'Deep Sea Tome',
        blurb: 'magical shield rebuild +4 on fire',
        rarity: 'uncommon',
        reward: { kind: 'item', item: ITEMS['deepsea-tome'] },
      },
      {
        name: 'Bloodbloom Curse',
        blurb: 'bleed the fallen: permanent potency',
        rarity: null,
        reward: {
          kind: 'innate',
          innate: { name: 'Bloodbloom', blurb: 'permanent potency', potencyPermilles: 150, stability: -4 },
        },
      },
    ],
  };

  const SLOTS = ['helmet', 'body', 'boots', 'hand', 'ring', 'necklace'];
  const slotCapacity = (slot) => (slot === 'hand' || slot === 'ring' ? 2 : 1);

  function freshBattle(waveIndex) {
    const wave = WAVES[waveIndex];
    return {
      round: 0,
      over: null,
      designated: null,
      queuedPotion: null,
      stepping: false,
      player: {
        name: PLAYER_SOURCE,
        health: { current: null, max: 60 }, // current filled from run health
        magicalShield: { current: 8, max: 8 },
        physicalShield: { current: 8, max: 8 },
        poison: null,
        stunned: false,
        chances: { crit: 100, critDamage: 150, dodge: 50, stun: 0, counter: 50, luck: 0 },
        resistances: neutralResistances(),
        attacks: [{ damageType: 'physical', potency: 10 }],
      },
      enemies: wave.formation.map((entry, index) => ({
        id: waveIndex * 10 + index + 1,
        name: entry.name,
        essence: rosterEssence(waveIndex),
        innatePoison: null,
        health: { current: entry.health, max: entry.health },
        magicalShield: { current: 8, max: 8 },
        physicalShield: { current: 8, max: 8 },
        poison: null,
        stunned: false,
        chances: { crit: 50, critDamage: 100, dodge: 80, stun: 60, counter: 30, luck: 0 },
        resistances: neutralResistances(),
        attacks: [{ damageType: 'physical', potency: 3 + waveIndex }],
      })),
    };
  }

  function neutralResistances() {
    const resp = { kind: 'resistant', amount: 0 };
    return { physical: resp, solar: resp, lunar: resp, poison: resp };
  }

  function rosterEssence(waveIndex) {
    return { solar: 6 + Math.floor((waveIndex - 1) / 2), lunar: 3 + Math.floor((waveIndex - 1) / 3) };
  }

  // Per-fight accumulators for the battleSummary/sessionTotals snapshot fields.
  function freshFightStats() {
    return { damageDealt: 0, damageTaken: 0, kills: 0, essenceSolar: 0, essenceLunar: 0 };
  }

  // The incoming-wave preview (contract: snapshot.wavePreview), shaped like
  // the real engine's generateWave rows and consistent with the battle data.
  function waveRoster(waveIndex) {
    const wave = WAVES[Math.min(Math.max(waveIndex, 1), 3)];
    return wave.formation.map((entry) => ({
      name: entry.name,
      health: entry.health,
      magicalShield: 8,
      physicalShield: 8,
      attacks: [{ damageType: 'physical', potency: 3 + waveIndex }],
      essence: rosterEssence(waveIndex),
      innatePoison: null,
      resistances: neutralResistances(),
    }));
  }

  // One row per set with an equipped member (pack items never count — the
  // core's semantics).
  function setProgressOf(loadout) {
    const rows = [];
    for (const set of Object.values(SETS)) {
      const equipped = loadout.filter((item) => item.set && item.set.id === set.id).length;
      if (equipped === 0) continue;
      rows.push({
        id: set.id,
        name: set.name,
        equipped,
        total: set.members.length,
        threshold: set.threshold,
        active: equipped >= set.threshold,
        bonusName: set.bonusName,
        bonusBlurb: set.bonusBlurb,
      });
    }
    return rows;
  }

  // The Balanced Alignment fold: one physical AND one magic archetype in the
  // loadout (same rule as the engine's affinityBonus).
  function affinityFoldOf(loadout) {
    const physical = loadout.some((item) => item.archetype === 'physical');
    const magic = loadout.some((item) => item.archetype === 'magic');
    return physical && magic
      ? { name: 'Balanced Alignment', potencyPermilles: 150 }
      : null;
  }

  // The chance-slot fold the real engine performs (items.rs applyChances),
  // so the doll stats read the same between engines.
  function foldChances(defs) {
    const profile = { counterChance: 0, critChance: 0, critDamage: 0, dodge: 0, luck: 0, stunChance: 0 };
    for (const def of defs) {
      for (const effect of def.effects || []) {
        if (effect.kind === 'counterChance') profile.counterChance += effect.amount;
        else if (effect.kind === 'critChance') profile.critChance += effect.amount;
        else if (effect.kind === 'critDamage') profile.critDamage += effect.amount;
        else if (effect.kind === 'dodge') profile.dodge += effect.amount;
        else if (effect.kind === 'luck') profile.luck += effect.amount;
        else if (effect.kind === 'stunChance') profile.stunChance += effect.amount;
      }
    }
    return {
      counter: profile.counterChance,
      crit: profile.critChance,
      critDamage: profile.critDamage,
      dodge: profile.dodge,
      luck: profile.luck,
      stun: profile.stunChance,
    };
  }

  class MockGame {
    constructor(seed) {
      this.seed = seed;
      this.subscribers = new Set();
      this.resetRun(seed);
    }

    resetRun(seed) {
      this.phase = 'manage';
      this.wave = 1;
      this.seed = seed ?? this.seed ?? 85;
      this.autobattle = true;
      this.health = 60;
      this.maxHealth = 60;
      this.solar = 0;
      this.lunar = 0;
      this.stability = 60;
      this.state = { kind: 'blank' };
      this.potencyBuff = 0;
      this.retreatSpent = false;
      this.loadout = [clone(ITEMS['iron-sword'])];
      // The spare fang in the pack gives the standalone demo a same-slot
      // cross-zone swap to show off (pack hand item ↔ equipped hand item).
      this.pack = [clone(ITEMS['amber-ring']), clone(ITEMS['ash-robe']), clone(ITEMS['venomsoak-fang'])];
      this.belt = [clone(POTIONS.healing), clone(POTIONS.purifying), clone(POTIONS.potency)];
      this.innates = [];
      this.acquired = [];
      this.offers = null;
      this.messages = [];
      this.log = [];
      this.battle = null;
      this.roundIndex = 0;
      this.queue = [];
      this.roundLog = null;
      this.pendingOutcome = null;
      this.battleSummary = null;
      this.sessionTotals = {
        battlesWon: 0, retreats: 0, rewardsTaken: 0, rewardsSkipped: 0,
        damageDealt: 0, damageTaken: 0, kills: 0,
      };
      this.fightStats = freshFightStats();
      this.notify();
    }

    // ===== contract API =====

    getState() {
      const carried = this.loadout.reduce((sum, item) => sum + item.weight, 0) +
        this.pack.reduce((sum, item) => sum + item.weight, 0);
      const capacity = 10 + Math.floor(this.stability / 10);
      const potency = 10 + this.loadout.concat(this.pack).reduce((sum, item) =>
        sum + item.effects.reduce((inner, effect) => inner + (effect.kind === 'potency' ? effect.amount : 0), 0), 0);
      return {
        phase: this.phase,
        wave: this.wave,
        seed: this.seed,
        autobattle: this.autobattle,
        health: this.health,
        maxHealth: this.maxHealth,
        solar: this.solar,
        lunar: this.lunar,
        stability: this.stability,
        effectiveStability: this.stability,
        state: clone(this.state),
        potencyBuff: this.potencyBuff,
        retreatSpent: this.retreatSpent,
        weight: { carried, capacity },
        strikePreview: potency,
        loadout: clone(this.loadout),
        pack: clone(this.pack),
        belt: clone(this.belt),
        chances: foldChances(this.loadout.concat(this.pack)),
        innates: clone(this.innates),
        acquired: clone(this.acquired),
        offers: this.offers ? clone(this.offers) : null,
        wavePreview: this.phase === 'manage'
          ? clone(waveRoster(this.wave))
          : this.phase === 'reward'
            ? clone(waveRoster(this.wave + 1))
            : null,
        wavePreviewFor: this.phase === 'manage' ? this.wave
          : this.phase === 'reward' ? this.wave + 1
            : null,
        sets: setProgressOf(this.loadout),
        affinity: affinityFoldOf(this.loadout),
        battleSummary: this.battleSummary ? clone(this.battleSummary) : null,
        sessionTotals: clone(this.sessionTotals),
        messages: clone(this.messages),
        log: clone(this.log),
        battle: this.battle ? clone(this.battle) : null,
      };
    }

    subscribe(fn) {
      this.subscribers.add(fn);
      return () => this.subscribers.delete(fn);
    }

    notify() {
      const snapshot = this.getState();
      for (const fn of [...this.subscribers]) fn(snapshot);
    }

    say(message) {
      this.messages.push(message);
      if (this.messages.length > 4) this.messages.splice(0, this.messages.length - 4);
    }

    step() {
      if (this.phase !== 'battle') {
        return { kind: 'error', message: 'no battle to step' };
      }
      const battle = this.battle;
      if (!battle) {
        return { kind: 'error', message: 'no battle to step' };
      }
      if (this.pendingOutcome) {
        // The resolving exchange went out on the previous call; the outcome
        // rides this one so the killing blow's event is never swallowed.
        const outcome = this.pendingOutcome;
        this.pendingOutcome = null;
        if (outcome !== 'ongoing' && !battle.over) {
          battle.over = { result: outcome === 'victory' ? 'victory' : 'defeat' };
          battle.designated = null;
          this.settleBattle(outcome);
          if (outcome === 'defeat') this.phase = 'runEnd';
        }
        this.notify();
        return { kind: 'roundComplete', outcome };
      }
      if (battle.over) {
        const outcome = battle.over.result === 'victory' ? 'victory' :
          battle.over.result === 'defeated' || battle.over.result === 'defeat' ? 'defeat' : 'stalemate';
        return { kind: 'roundComplete', outcome };
      }
      if (this.queue.length === 0) {
        // Open the next scripted round.
        this.roundIndex += 1;
        const wave = WAVES[this.wave];
        const round = wave.rounds[this.roundIndex - 1];
        if (!round) {
          // Script exhausted without an ending: hold as a stalemate.
          battle.over = { result: 'stalemate' };
          return { kind: 'roundComplete', outcome: 'stalemate' };
        }
        battle.round = this.roundIndex;
        battle.stepping = true;
        this.queue = clone(round);
        this.roundLog = {
          round: this.roundIndex,
          strikes: [],
          dodges: [],
          stuns: [],
          itemTriggers: [],
          autoDrinks: [],
          queuedDrinks: [],
          enemiesRemaining: battle.enemies.filter((enemy) => enemy.health.current > 0).length,
          playerHealth: battle.player.health.current,
          playerMagicalShield: battle.player.magicalShield.current,
          playerPhysicalShield: battle.player.physicalShield.current,
          signature: this.solar + this.lunar,
          state: clone(this.state),
        };
      }
      const exchange = this.queue.shift();
      const event = this.applyExchange(exchange);
      if (this.queue.length === 0) {
        // The round is resolved: log it now, but return the resolving
        // exchange's own event — the outcome is reported by the NEXT step()
        // (pendingOutcome), so deaths and final blows always animate.
        battle.stepping = false;
        const wave = WAVES[this.wave];
        const isLast = this.roundIndex >= wave.rounds.length;
        const alive = battle.enemies.some((enemy) => enemy.health.current > 0);
        const playerAlive = battle.player.health.current > 0;
        let outcome = 'ongoing';
        if (isLast && (wave.outcome === 'victory' || !alive)) outcome = 'victory';
        if (isLast && wave.outcome === 'defeat') outcome = 'defeat';
        if (!playerAlive) outcome = 'defeat';
        if (!alive && wave.outcome !== 'defeat') outcome = 'victory';
        this.roundLog.enemiesRemaining = battle.enemies.filter((enemy) => enemy.health.current > 0).length;
        this.roundLog.playerHealth = Math.max(0, battle.player.health.current);
        this.roundLog.playerMagicalShield = battle.player.magicalShield.current;
        this.roundLog.playerPhysicalShield = battle.player.physicalShield.current;
        this.log.push(this.roundLog);
        this.roundLog = null;
        this.pendingOutcome = outcome;
        this.notify();
        return { kind: 'exchange', event };
      }
      this.notify();
      return { kind: 'exchange', event };
    }

    applyExchange(exchange) {
      const battle = this.battle;
      const byName = (name) => (name === PLAYER_SOURCE ? battle.player :
        battle.enemies.find((enemy) => enemy.name === name));
      const log = this.roundLog;
      if (exchange.t === 'strike') {
        const source = byName(exchange.from);
        const target = byName(exchange.to);
        let shield = exchange.sh || 0;
        let health = exchange.hp || 0;
        // Shields absorb before health; poison bypasses both.
        if (exchange.type === 'poison') {
          // Poison bypasses shields entirely.
          shield = 0;
        } else if (shield > 0) {
          // Shields absorb before health; physical first, then magical.
          const toPhysical = Math.min(shield, target.physicalShield.current);
          target.physicalShield.current -= toPhysical;
          const toMagical = Math.min(shield - toPhysical, target.magicalShield.current);
          target.magicalShield.current -= toMagical;
        }
        const before = target.health.current;
        target.health.current = Math.max(0, target.health.current - health);
        const strike = {
          crit: !!exchange.crit,
          damage: { health: before - target.health.current, shield: shield, power: health + shield },
          damageType: exchange.type,
          source: source ? source.name : exchange.from,
          target: target ? target.name : exchange.to,
        };
        if (log) log.strikes.push(strike);
        // Contract battle stats: direct-strike health damage only (poison
        // ticks excluded), plus the essence the fight grants.
        const stats = this.fightStats;
        if (strike.damageType !== 'poison') {
          if (strike.source === PLAYER_SOURCE) stats.damageDealt += strike.damage.health;
          if (strike.target === PLAYER_SOURCE) stats.damageTaken += strike.damage.health;
        }
        if (target.health.current === 0 && before > 0) {
          const essence = target === battle.player ? null : target.essence;
          if (essence) {
            this.solar += essence.solar;
            this.lunar += essence.lunar;
            stats.kills += 1;
            stats.essenceSolar += essence.solar;
            stats.essenceLunar += essence.lunar;
          }
          if (log) {
            // Record the death as a strike with zero remaining health so the
            // log line names the fallen.
            log.strikes.push({ crit: strike.crit, damage: { health: 0, shield: 0, power: 0 },
              damageType: 'death', source: strike.source, target: strike.target });
          }
          this.say(`${strike.target} falls — +${essence ? essence.solar : 0} solar, +${essence ? essence.lunar : 0} lunar`);
        }
        return { kind: 'strike', strike };
      }
      if (exchange.t === 'dodge') {
        const dodge = { attacker: exchange.attacker, victim: exchange.victim };
        if (log) log.dodges.push(dodge);
        return { kind: 'dodge', dodge };
      }
      if (exchange.t === 'stun') {
        const target = byName(exchange.target);
        if (target) target.stunned = true;
        if (log) log.stuns.push({ target: exchange.target });
        return { kind: 'stun', stun: { target: exchange.target } };
      }
      if (exchange.t === 'poison') {
        const target = byName(exchange.target);
        if (exchange.tick) {
          const before = target.health.current;
          target.health.current = Math.max(0, target.health.current - exchange.per);
          const strike = {
            crit: false,
            damage: { health: before - target.health.current, shield: 0, power: exchange.per },
            damageType: 'poison',
            source: exchange.source,
            target: target.name,
          };
          if (log) log.strikes.push(strike);
          if (target.health.current === 0 && before > 0) {
            this.say(`${target.name} succumbs to poison`);
          }
          return { kind: 'strike', strike };
        }
        target.poison = { damagePerTick: exchange.per, rounds: exchange.rounds };
        return { kind: 'poison', source: exchange.source, target: target.name,
          poison: { damagePerTick: exchange.per, rounds: exchange.rounds } };
      }
      return { kind: 'unknown' };
    }

    settleBattle(outcome) {
      const battle = this.battle;
      const stats = this.fightStats;
      // The manage briefing's last-battle block: what the fight cost and
      // granted, straight from the tracked stats.
      this.battleSummary = {
        wave: this.wave,
        rounds: this.roundIndex,
        damageDealt: stats.damageDealt,
        damageTaken: stats.damageTaken,
        kills: stats.kills,
        essenceSolar: stats.essenceSolar,
        essenceLunar: stats.essenceLunar,
      };
      const totals = this.sessionTotals;
      totals.damageDealt += stats.damageDealt;
      totals.damageTaken += stats.damageTaken;
      totals.kills += stats.kills;
      if (outcome === 'victory') {
        totals.battlesWon += 1;
        this.health = Math.max(1, battle.player.health.current);
        this.offers = clone(OFFERS[this.wave] || OFFERS[2]);
        this.phase = 'reward';
        this.say(`Wave ${this.wave} cleared — choose a reward`);
      } else {
        this.health = Math.max(0, battle.player.health.current);
        this.say('The run ends here.');
      }
      this.battle = null;
      this.queue = [];
      this.roundIndex = 0;
    }

    // ===== manage-phase actions =====

    equipFromPack(packIndex) {
      if (this.phase !== 'manage') return { ok: false, message: 'equipment swaps happen between waves' };
      const item = this.pack[packIndex];
      if (!item) return { ok: false, message: 'no item carried there' };
      if (!item.slot) return { ok: false, message: 'carried items have no slot to equip into' };
      const worn = this.loadout.filter((other) => other.slot === item.slot).length;
      if (worn >= slotCapacity(item.slot)) {
        return { ok: false, message: `${item.slot} slots full (${worn}/${slotCapacity(item.slot)})` };
      }
      const carried = this.weightCarried();
      const capacity = 10 + Math.floor(this.stability / 10);
      if (carried + item.weight > capacity) {
        return { ok: false, message: `too heavy (${carried + item.weight}/${capacity})` };
      }
      this.pack.splice(packIndex, 1);
      this.loadout.push(item);
      this.say(`equipped ${item.name} in ${item.slot}`);
      this.notify();
      return { ok: true, message: `equipped ${item.name}` };
    }

    unequipToPack(loadoutIndex) {
      if (this.phase !== 'manage') return { ok: false, message: 'equipment swaps happen between waves' };
      const item = this.loadout[loadoutIndex];
      if (!item) return { ok: false, message: 'nothing equipped there' };
      if (this.pack.length >= 4) return { ok: false, message: 'pack full (4/4)' };
      this.loadout.splice(loadoutIndex, 1);
      this.pack.push(item);
      this.say(`unequipped ${item.name} into the pack`);
      this.notify();
      return { ok: true, message: `unequipped ${item.name}` };
    }

    weightCarried() {
      return this.loadout.concat(this.pack).reduce((sum, item) => sum + item.weight, 0);
    }

    // The make-room counterpart to a blocked reward: destroy an item outright,
    // freeing its slot position and weight. Manage AND reward — the player
    // must be able to make room while a reward is on screen.
    discard(zone, index) {
      if (this.phase !== 'manage' && this.phase !== 'reward') {
        return { ok: false, message: 'the trash waits for the manage or reward phase' };
      }
      const list = zone === 'pack' ? this.pack : zone === 'loadout' ? this.loadout : null;
      if (!list) return { ok: false, message: 'only the pack and the loadout can be trashed' };
      const item = list[index];
      if (!item) return { ok: false, message: 'nothing there to discard' };
      list.splice(index, 1);
      this.say(`discarded ${item.name} from the ${zone}`);
      this.notify();
      return { ok: true, message: `discarded ${item.name}` };
    }

    drinkPotion(beltIndex) {
      if (this.phase !== 'manage') return { ok: false, message: 'potions drink between waves or in battle' };
      const potion = this.belt[beltIndex];
      if (!potion) return { ok: false, message: 'no potion on the belt there' };
      if (potion.id === 'healing') {
        if (this.health >= this.maxHealth) {
          return { ok: false, message: 'already at full health — the potion is refused without spending' };
        }
        const restored = Math.min(20, this.maxHealth - this.health);
        this.health += restored;
        this.belt.splice(beltIndex, 1);
        this.say(`you drink the Healing Potion — +${restored} health`);
      } else if (potion.id === 'purifying') {
        if (this.state.kind !== 'corrupted') {
          return { ok: false, message: 'you are not corrupted — the elixir is refused without spending' };
        }
        this.state = { kind: 'blank' };
        this.belt.splice(beltIndex, 1);
        this.say('you drink the Purifying Potion — corruption cleansed');
      } else {
        if (this.potencyBuff > 0) {
          return { ok: false, message: 'a potency draught is already readied' };
        }
        this.potencyBuff = 200;
        this.belt.splice(beltIndex, 1);
        this.say('you drink the Draught of Potency — the next battle runs hot');
      }
      this.notify();
      return { ok: true, message: ' drunk' };
    }

    toggleAutobattle() {
      if (this.phase !== 'manage') return { ok: false, message: 'the setting flips between waves' };
      this.autobattle = !this.autobattle;
      this.say(`autobattle ${this.autobattle ? 'on — rounds resolve themselves' : 'off — you command between rounds'}`);
      this.notify();
      return { ok: true, message: 'autobattle toggled' };
    }

    startBattle() {
      if (this.phase !== 'manage') return { ok: false, message: 'no manage phase to leave' };
      this.battle = freshBattle(this.wave);
      this.battle.player.health.current = this.health;
      this.log = [];
      this.roundIndex = 0;
      this.queue = [];
      this.roundLog = null;
      this.pendingOutcome = null;
      this.fightStats = freshFightStats();
      this.phase = 'battle';
      this.say(`Wave ${this.wave} — the formation closes in`);
      this.notify();
      return { ok: true, message: 'the wave begins' };
    }

    // ===== battle-phase actions =====

    designate(enemyId) {
      if (this.phase !== 'battle' || !this.battle) return { ok: false, message: 'nothing to designate' };
      if (this.autobattle) return { ok: false, message: 'autobattle is on — turn it off to designate targets' };
      const enemy = this.battle.enemies.find((candidate) => candidate.id === enemyId);
      if (!enemy || enemy.health.current <= 0) {
        return { ok: false, message: 'no enemy standing there' };
      }
      this.battle.designated = enemyId;
      this.say(`designated ${enemy.name}`);
      this.notify();
      return { ok: true, message: `designated ${enemy.name}` };
    }

    drink(beltIndex) {
      if (this.phase !== 'battle' || !this.battle || this.battle.stepping) {
        return { ok: false, message: 'drinks land between rounds' };
      }
      const potion = this.belt[beltIndex];
      if (!potion) return { ok: false, message: 'no potion on the belt there' };
      if (potion.id === 'healing') {
        const before = this.battle.player.health.current;
        this.battle.player.health.current = Math.min(
          this.battle.player.health.max, before + 20);
        const restored = this.battle.player.health.current - before;
        this.belt.splice(beltIndex, 1);
        this.say(`you drink the Healing Potion — +${restored} health`);
      } else if (potion.id === 'purifying') {
        this.say('the elixir lands — its effect takes hold now');
      } else {
        this.potencyBuff = Math.max(this.potencyBuff, 100);
        this.say('the draught lands — potency rises for the rest of the battle');
      }
      this.notify();
      return { ok: true, message: ' drunk' };
    }

    queuePotion(beltIndex) {
      if (this.phase !== 'battle' || !this.battle || this.battle.stepping) {
        return { ok: false, message: 'queues land between rounds' };
      }
      if (!this.autobattle) return { ok: false, message: 'turn autobattle on to queue potions' };
      const potion = this.belt[beltIndex];
      if (!potion) return { ok: false, message: 'no potion on the belt there' };
      if (this.battle.queuedPotion !== null) {
        return { ok: false, message: 'a potion is already queued — it applies next turn' };
      }
      this.battle.queuedPotion = beltIndex;
      this.say('potion queued — it applies at the start of your next turn');
      this.notify();
      return { ok: true, message: 'queued' };
    }

    firePackItem(packIndex) {
      if (this.phase !== 'battle' || !this.battle || this.battle.stepping || this.autobattle) {
        return { ok: false, message: 'carried items fire between rounds, setting off' };
      }
      const item = this.pack[packIndex];
      if (!item) return { ok: false, message: 'no carried item there' };
      this.battle.player.magicalShield.current = Math.min(
        this.battle.player.magicalShield.max, this.battle.player.magicalShield.current + 4);
      this.say(`you fire ${item.name} — the effect lands now`);
      this.notify();
      return { ok: true, message: 'fired' };
    }

    retreat() {
      if (this.phase !== 'battle' || !this.battle) return { ok: false, message: 'you cannot retreat from here' };
      if (this.battle.stepping) return { ok: false, message: 'the retreat waits for a between-rounds pause' };
      if (this.retreatSpent) {
        return { ok: false, message: 'the retreat is spent — this run has no retreat left' };
      }
      this.retreatSpent = true;
      const stats = this.fightStats;
      this.sessionTotals.retreats += 1;
      this.sessionTotals.damageDealt += stats.damageDealt;
      this.sessionTotals.damageTaken += stats.damageTaken;
      this.sessionTotals.kills += stats.kills;
      this.battleSummary = {
        wave: this.wave,
        rounds: this.roundIndex,
        damageDealt: stats.damageDealt,
        damageTaken: stats.damageTaken,
        kills: stats.kills,
        essenceSolar: stats.essenceSolar,
        essenceLunar: stats.essenceLunar,
      };
      // The wave repeats: a fresh fight of the same index with the attrition
      // carried out.
      const carriedHealth = this.battle.player.health.current;
      this.health = Math.max(1, carriedHealth);
      this.battle = freshBattle(this.wave);
      this.battle.player.health.current = this.health;
      this.log = [];
      this.roundIndex = 0;
      this.queue = [];
      this.roundLog = null;
      this.pendingOutcome = null;
      this.fightStats = freshFightStats();
      this.say('you retreat — the wave repeats with the wounds you carry');
      this.notify();
      return { ok: true, message: 'retreated — the wave repeats' };
    }

    // ===== reward phase =====

    chooseReward(offerIndex) {
      if (this.phase !== 'reward' || !this.offers) {
        return { ok: false, message: 'there is no offer to take' };
      }
      const offer = this.offers[offerIndex];
      if (!offer) return { ok: false, message: 'no offer there' };
      const reward = offer.reward;
      if (reward.kind === 'item') {
        const worn = this.loadout.filter((item) => item.slot === reward.item.slot).length;
        if (worn < slotCapacity(reward.item.slot)) {
          this.acquired.push(offer.name);
          this.loadout.push(clone(reward.item));
          this.sessionTotals.rewardsTaken += 1;
          this.say(`acquired ${offer.name} — equipped in ${reward.item.slot}`);
        } else if (this.pack.length < 4) {
          this.acquired.push(offer.name);
          this.pack.push(clone(reward.item));
          this.sessionTotals.rewardsTaken += 1;
          this.say(`acquired ${offer.name} — squired in pack`);
        } else {
          // The silent "left behind" is gone: a blocked offer is REFUSED,
          // directing the player to skip or trash something first.
          return {
            ok: false,
            message: `${offer.name} fits nowhere — skip the reward or trash something first`,
          };
        }
      } else if (reward.kind === 'potion') {
        if (this.belt.length < 3) {
          this.belt.push(clone(POTIONS[reward.id]));
          this.acquired.push(offer.name);
          this.sessionTotals.rewardsTaken += 1;
          this.say(`acquired ${offer.name} — belted`);
        } else {
          // The belt rule stands: a full belt still leaves the potion behind.
          this.sessionTotals.rewardsTaken += 1;
          this.say(`acquired ${offer.name} — the belt is full, left behind`);
        }
      } else {
        this.innates.push(clone(reward.innate));
        this.acquired.push(offer.name);
        this.sessionTotals.rewardsTaken += 1;
        this.say(`awakened ${offer.name} — permanent, weighs nothing`);
      }
      this.offers = null;
      this.wave += 1;
      this.phase = 'manage';
      this.notify();
      return { ok: true, message: 'reward taken' };
    }

    // The pressure valve: forgo the offer without taking anything; the wave
    // still advances.
    skipReward() {
      if (this.phase !== 'reward' || !this.offers) {
        return { ok: false, message: 'there is no offer to skip' };
      }
      this.sessionTotals.rewardsSkipped += 1;
      this.offers = null;
      this.wave += 1;
      this.phase = 'manage';
      this.say('you leave the offer behind — the wave advances');
      this.notify();
      return { ok: true, message: 'reward skipped — the wave advances' };
    }

    // The drag-and-drop flip-flop seam: swap two items' positions when the
    // rules allow (slot type + capacity, two-handed, weight). A swap moves
    // both items, so total weight never changes — capacity cannot fail here.
    swap(from, to) {
      if (this.phase !== 'manage') {
        return { ok: false, message: 'equipment swaps happen between waves' };
      }
      const lists = { pack: this.pack, loadout: this.loadout };
      const fromList = lists[from && from.zone];
      const toList = lists[to && to.zone];
      if (!fromList || !toList) return { ok: false, message: 'only the pack and the loadout can swap' };
      const a = fromList[from.index];
      const b = toList[to.index];
      if (!a || !b) return { ok: false, message: 'nothing there to swap' };
      if (from.zone !== to.zone) {
        // Cross-zone: the incoming item must fit the target's slot type.
        if (a.slot !== b.slot) {
          return { ok: false, message: `${a.name} doesn't fit the ${b.slot || 'carried'} position` };
        }
        if (a.twoHanded && b.slot === 'hand') {
          // The other hand must be free: every hand item except the swap
          // target (and, cross-zone, the from-side position) counts against.
          const otherHand = this.loadout.some((item, index) =>
            item.slot === 'hand' &&
            !(to.zone === 'loadout' && index === to.index) &&
            !(from.zone === 'loadout' && index === from.index));
          if (otherHand) {
            return { ok: false, message: 'a two-handed weapon needs the other hand free' };
          }
        }
      }
      // Same-zone swaps just exchange positions; cross-zone swaps exchange
      // membership. Both keep every item, so weight is untouched.
      if (from.zone === to.zone) {
        const tmp = fromList[from.index];
        fromList[from.index] = fromList[to.index];
        fromList[to.index] = tmp;
      } else {
        fromList[from.index] = b;
        toList[to.index] = a;
      }
      this.say(`swapped ${a.name} and ${b.name}`);
      this.notify();
      return { ok: true, message: `swapped ${a.name} and ${b.name}` };
    }

    newRun(seed) {
      this.resetRun(seed ?? this.seed);
      return { ok: true, message: 'a fresh run begins' };
    }
  }

  GAME.mock = {
    createGame(options) {
      return new MockGame(options && options.seed);
    },
  };
})();