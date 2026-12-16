// Engine lane: the run state machine — a port of prototype/src/{run,playback}.rs
// responsibilities: phases (manage → battle → reward → runEnd), the actions,
// seed wiring (battle_seed for fights, offer_seed for offers), apply_choice
// routing, carry_back attrition, and the snapshot the UI reads.
//
// Deviations from the Bevy prototype, deliberate and documented:
// - The engine is step-driven: `game.step()` drives one exchange; the UI owns
//   all pacing (the Bevy clock lives in playback.rs and is replaced by the
//   contract's step seam).
// - `BattleState.queuedPotion` reports the belt index recorded at queue time
//   (the belt can shift under consumption; the queued potion itself rides the
//   battle).
// - The snapshot's `state` for `corrupted` carries `ticks: 0`: Rust's
//   Corrupted state has no tick counter, and the contract's shape asks for
//   one; the placeholder is inert.
// - Meta progression (shards, relics, save slot) is out of scope: the offer
//   pool's unlocked-relic contribution is always empty.
window.GAME = window.GAME || {};
(function () {
  'use strict';

  const data = window.GAME.data;
  const combat = window.GAME.combat;
  const rng = window.GAME.rng;

  // run.rs constants.
  const START_HEALTH = 60;
  const START_MAGICAL_SHIELD = 6;
  const START_PHYSICAL_SHIELD = 6;
  const BASE_POTENCY = 10;
  const BASE_STABILITY = 60;
  const DEFAULT_SEED = 0x55;

  const SLOT_NAMES = { body: 'Body', boots: 'Boots', hand: 'Hand', helmet: 'Helmet', necklace: 'Necklace', ring: 'Ring' };

  const cloneItem = (item) => ({ id: item.id, condition: item.condition });
  const defsOf = (items) => items.map((item) => data.catalog[item.id]);

  // run.rs: the one-line display of an item for the manage lists.
  const itemLine = (def, item) => {
    const slot = def.slot === null ? 'carried' : SLOT_NAMES[def.slot];
    const handed = def.twoHanded ? ' · 2-handed' : '';
    return `${slot} · ${def.archetype} · ${item.condition}%${handed}`;
  };

  // run.rs left_behind_reason: names the failed constraint.
  const leftBehindReason = (items, rejection, weight, capacity) => {
    if (rejection.code === 'noSlot') {
      const packed = data.packCapacity();
      return `pack full (${packed}/${packed})`;
    }
    if (rejection.code === 'slotFull') {
      const slot = rejection.slot;
      const taken = data.slotPositions(defsOf(items), slot);
      const slotCap = data.slotCapacity(slot);
      const plural = slotCap === 1 ? 'slot' : 'slots';
      return `${SLOT_NAMES[slot].toLowerCase()} ${plural} full (${taken}/${slotCap})`;
    }
    return `too heavy (${weight}/${capacity})`;
  };

  // The one-line reason a manage-phase equip move was rejected: which slot
  // is full at its capacity, the weight the loadout would exceed, or the
  // slotless refusal (run.rs move_rejection_reason).
  const equipMoveRejectionMessage = (state, def, rejection) => {
    if (rejection.code === 'noSlot') return 'no slot — stays carried';
    const carried = data.totalWeight(defsOf(state.items));
    return leftBehindReason(
      state.items,
      rejection,
      carried + data.archetypeWeight(def.archetype),
      data.weightCapacity(state.stats.stability),
    );
  };

  const createGame = (options) => {
    const seed = options && options.seed !== undefined ? Number(options.seed) : DEFAULT_SEED;
    const subscribers = new Set();

    const freshRun = (runSeed) => ({
      acquired: [],
      autobattle: true,
      battle: null,
      health: START_HEALTH,
      innates: [],
      items: [],
      // The last COMPLETED fight's summary (victory/defeat/retreat),
      // null before the first completed fight.
      lastBattle: null,
      log: [],
      messages: [],
      offers: null,
      pack: [],
      phase: 'manage',
      potencyBuff: 0,
      potions: data.startingKit(),
      retreatSpent: false,
      seed: runSeed,
      // Cumulative over the run (contract `sessionTotals`).
      sessionTotals: {
        battlesWon: 0,
        damageDealt: 0,
        damageTaken: 0,
        kills: 0,
        retreats: 0,
        rewardsSkipped: 0,
        rewardsTaken: 0,
      },
      state: { kind: 'blank' },
      stats: { lunar: 0, solar: 0, stability: BASE_STABILITY },
      wave: 1,
    });

    let run = freshRun(seed);

    const notify = () => {
      const snapshot = getState();
      for (const fn of subscribers) fn(snapshot);
    };

    const push = (state, message) => {
      state.messages.push(message);
      if (state.messages.length > 16) state.messages.splice(0, state.messages.length - 16);
    };

    const ok = (state, message) => {
      push(state, message);
      notify();
      return { ok: true, message };
    };

    const reject = (state, message) => ({ ok: false, message });

    // ---- run.rs folds the engine reads ------------------------------------

    const runLuck = (state) => data.chancesOf(defsOf(state.items).concat(defsOf(state.pack))).luck;

    const playerCombatant = (state) => {
      const combatant = combat.createCombatant(
        state.health, START_MAGICAL_SHIELD, START_PHYSICAL_SHIELD, BASE_POTENCY,
      );
      // Attrition: the carried Health is the current; the maximum stays the
      // run's budget.
      combatant.health.max = START_HEALTH;
      return {
        autobattle: state.autobattle,
        combatant,
        innates: state.innates.map((innate) => ({ ...innate })),
        items: state.items.map(cloneItem),
        pack: state.pack.map(cloneItem),
        potencyBuff: state.potencyBuff,
        potions: state.potions.map((potion) => ({ ...potion })),
        stats: {
          lunar: state.stats.lunar,
          solar: state.stats.solar,
          stability: data.effectiveStabilityWithInnates(
            BASE_STABILITY, defsOf(state.items), defsOf(state.pack), state.innates,
          ),
        },
        state: { ...state.state },
      };
    };

    // run.rs carry_back: only essence, the belt as the fight left it, the
    // loadout, and the lifecycle state carry over; the readied potency buff
    // dies with the battle.
    const carryBack = (state, battle) => {
      state.health = battle.player.combatant.health.current;
      state.stats.solar = battle.player.stats.solar;
      state.stats.lunar = battle.player.stats.lunar;
      state.state = battle.player.state;
      state.items = battle.player.items;
      state.potions = battle.player.potions;
      state.potencyBuff = 0;
    };

    // run.rs apply_choice, frontend policy: innate awakens; item routes
    // equip → pack → REFUSED (an item that fits nowhere directs the
    // player to skip or discard); potion belts or is left behind.
    // Returns `{ok, line}`: the refusal path mutates nothing.
    const applyChoice = (state, offer) => {
      const reward = offer.reward;
      if (reward.kind === 'innate') {
        state.innates.push({ ...reward.innate });
        state.acquired.push(reward.innate.name);
        return { ok: true, line: `awakened ${reward.innate.name} (${reward.innate.blurb}) — permanent, weighs nothing` };
      }
      if (reward.kind === 'potion') {
        const def = data.potionDefinitions[reward.potion];
        if (state.potions.length < data.balance.potionBeltCapacity) {
          state.potions.push({ id: reward.potion, uses: 1 });
          state.acquired.push(def.name);
          return { ok: true, line: `acquired ${def.name} (${def.blurb}) — belted (${state.potions.length}/${data.balance.potionBeltCapacity})` };
        }
        return { ok: true, line: `acquired ${def.name} (${def.blurb}) — belt full (${state.potions.length}/${data.balance.potionBeltCapacity}), left behind` };
      }
      const item = reward.item;
      const itemDef = data.catalog[item.id];
      const carried = data.totalWeight(defsOf(state.items));
      const candidate = data.archetypeWeight(itemDef.archetype);
      const capacity = data.weightCapacity(state.stats.stability);
      const rejection = data.equipRejection(defsOf(state.items), itemDef, state.stats.stability);
      if (rejection) {
        if (data.canPack(state.pack)) {
          state.pack.push(cloneItem(item));
          state.acquired.push(offer.name);
          return { ok: true, line: `acquired ${offer.name} (${offer.blurb}) — squired in pack (${state.pack.length}/${data.packCapacity()})` };
        }
        // The item fits nowhere: refused outright — the offer stays on
        // screen for a skip or a make-room discard.
        return {
          ok: false,
          line: `${leftBehindReason(state.items, rejection, carried + candidate, capacity)} — skip the reward or discard something first`,
        };
      }
      state.items.push(cloneItem(item));
      state.acquired.push(offer.name);
      const handed = itemDef.twoHanded ? ' (2-handed)' : '';
      const worn = itemDef.slot === null ? 'carried' : SLOT_NAMES[itemDef.slot];
      return {
        ok: true,
        line: `acquired ${offer.name} (${offer.blurb}) — equipped in ${worn}${handed} [${carried + candidate}/${capacity} weight]`,
      };
    };

    // run.rs use_potion, between waves: the refusals (clean purify, an
    // already-readied buff) report as rejections without spending the
    // potion.
    const usePotion = (state, index) => {
      const potion = state.potions[index];
      if (!potion) return { ok: false, line: 'no potion at that position' };
      if (potion.id === 'healing') {
        const standing = state.health;
        state.health = Math.min(START_HEALTH, standing + data.balance.healingPotionRestore);
        consumeBeltPotion(state, index);
        return { ok: true, line: `you drink — +${state.health - standing} health (now ${state.health})` };
      }
      if (potion.id === 'purifying') {
        if (state.state.kind === 'corrupted') {
          state.state = { kind: 'blank' };
          consumeBeltPotion(state, index);
          return { ok: true, line: 'you drink — the corruption cleanses' };
        }
        return { ok: false, line: 'no corruption to cleanse — the potion stays on the belt' };
      }
      if (state.potencyBuff > 0) {
        return { ok: false, line: 'a potency buff is already readied — the potion stays on the belt' };
      }
      state.potencyBuff = data.balance.potencyPotionPermilles;
      consumeBeltPotion(state, index);
      return { ok: true, line: 'you drink — the next fight strikes harder' };
    };

    const consumeBeltPotion = (state, index) => {
      const potion = state.potions[index];
      potion.uses -= 1;
      if (potion.uses <= 0) state.potions.splice(index, 1);
    };

    // ---- the battle lifecycle ------------------------------------------------

    const startBattle = () => {
      if (run.phase !== 'manage') return reject(run, 'the battle is already under way');
      const foes = data.generateWave(run.wave).enemies;
      run.battle = combat.createBattle(
        playerCombatant(run), foes, rng.battleSeed(run.seed, run.wave),
      );
      run.phase = 'battle';
      run.log = [];
      run.offers = null;
      return ok(run, `wave ${run.wave} — the fight begins`);
    };

    // The last completed fight's summary: direct-strike health damage
    // only (poison ticks excluded), the fight's essence grants, kills
    // (the formation's size less the standing survivors), and the round
    // count. `run.stats` still holds the pre-fight baseline here — the
    // caller folds the fight back after.
    const battleSummaryOf = (fought, stats) => {
      let damageDealt = 0;
      let damageTaken = 0;
      for (const entry of fought.trace) {
        for (const strike of entry.strikes) {
          if (strike.damageType === 'poison') continue;
          if (strike.source === 'player' && strike.target !== 'player') {
            damageDealt += strike.damage.health;
          } else if (strike.target === 'player') {
            damageTaken += strike.damage.health;
          }
        }
      }
      return {
        damageDealt,
        damageTaken,
        essenceLunar: fought.player.stats.lunar - stats.lunar,
        essenceSolar: fought.player.stats.solar - stats.solar,
        kills: data.generateWave(run.wave).enemies.length - fought.enemies.length,
        rounds: fought.trace.length,
        wave: run.wave,
      };
    };

    // The battle's terminal outcome folds back into the run: a victory
    // reveals the seeded offers; defeat or stalemate ends the run.
    const finishBattle = (result) => {
      const fought = run.battle;
      const summary = battleSummaryOf(fought, run.stats);
      run.lastBattle = summary;
      run.sessionTotals.damageDealt += summary.damageDealt;
      run.sessionTotals.damageTaken += summary.damageTaken;
      run.sessionTotals.kills += summary.kills;
      run.log = fought.trace;
      carryBack(run, fought);
      run.battle = null;
      if (result === 'victory') {
        run.sessionTotals.battlesWon += 1;
        run.offers = data.offerRewards(run.seed, run.wave, runLuck(run));
        run.phase = 'reward';
      } else {
        run.phase = 'runEnd';
      }
    };

    const step = () => {
      if (run.phase !== 'battle' || !run.battle || run.battle.ended) {
        return { kind: 'noop', message: 'no battle in progress' };
      }
      const outcome = combat.step(run.battle);
      if (outcome.kind === 'roundComplete' && outcome.outcome !== 'ongoing') {
        finishBattle(outcome.outcome);
        notify();
        return outcome;
      }
      notify();
      return outcome;
    };

    // ---- snapshot ------------------------------------------------------------

    const setBonusStrings = (set) => {
      const bonus = set.bonus;
      const bonusName = bonus
        ? bonus.kind === 'potency' ? 'potency'
          : bonus.kind === 'stability' ? 'stability'
          : 'resistance'
        : null;
      const bonusBlurb = bonus
        ? bonus.kind === 'potency' ? `+${bonus.amount}‰ potency`
          : bonus.kind === 'stability' ? `+${bonus.amount} stability`
          : `+${bonus.amount} ${bonus.damageType} resistance`
        : null;
      return { bonusBlurb, bonusName };
    };

    // The set progress rows: one per set with an equipped member — pack
    // items never count (the core's semantics). Sorted equipped desc,
    // then id asc, so the order is pinned and deterministic.
    const setProgress = () => {
      const equipped = new Map();
      for (const item of run.items) {
        const def = data.catalog[item.id];
        equipped.set(def.set, (equipped.get(def.set) ?? 0) + 1);
      }
      const totals = new Map();
      for (const def of Object.values(data.catalog)) {
        totals.set(def.set, (totals.get(def.set) ?? 0) + 1);
      }
      const rows = [];
      for (const [id, count] of equipped) {
        const set = data.sets[id];
        const { bonusBlurb, bonusName } = setBonusStrings(set);
        rows.push({
          active: count >= set.threshold,
          bonusBlurb,
          bonusName,
          equipped: count,
          id,
          name: set.name,
          threshold: set.threshold,
          total: totals.get(id) ?? 0,
        });
      }
      rows.sort((a, b) => (
        b.equipped - a.equipped || (a.id < b.id ? -1 : (a.id > b.id ? 1 : 0))
      ));
      return rows;
    };

    const snapshotItem = (item) => {
      const def = data.catalog[item.id];
      const set = data.sets[def.set];
      const { bonusBlurb, bonusName } = setBonusStrings(set);
      return {
        archetype: def.archetype,
        blurb: def.blurb,
        condition: item.condition,
        effects: def.effects.map((effect) => ({ ...effect })),
        energyModifier: def.energyModifier,
        id: def.id,
        name: def.name,
        rarity: def.rarity,
        set: { bonusBlurb, bonusName, id: set.id, name: set.name, threshold: set.threshold },
        slot: def.slot,
        twoHanded: def.twoHanded,
        weight: data.archetypeWeight(def.archetype),
      };
    };

    // The contract's chance keys from an internal per-mille profile (the data
    // layer names the slots *Chance).
    const chancesOfProfile = (profile) => ({
      counter: profile.counterChance,
      crit: profile.critChance,
      critDamage: profile.critDamage,
      dodge: profile.dodge,
      luck: profile.luck,
      stun: profile.stunChance,
    });

    // The run-level fold (loadout + carried auras): the chances the combatant
    // enters the fight with. The doll stats show it between waves so the
    // panel never invents a profile the rules do not have.
    const runChances = (state) => chancesOfProfile(
      data.chancesOf(defsOf(state.items).concat(defsOf(state.pack))),
    );

    const combatantSnapshot = (combatant, name) => ({
      attacks: combatant.attacks.map((attack) => ({ ...attack })),
      chances: chancesOfProfile(combatant.chances),
      health: { ...combatant.health },
      magicalShield: { ...combatant.magicalShield },
      name,
      physicalShield: { ...combatant.physicalShield },
      poison: combatant.poison ? { ...combatant.poison } : null,
      resistances: {
        lunar: { ...combatant.resistances.lunar },
        physical: { ...combatant.resistances.physical },
        poison: { ...combatant.resistances.poison },
        solar: { ...combatant.resistances.solar },
      },
      stunned: combatant.stunned,
    });

    const enemySnapshot = (enemy) => ({
      ...combatantSnapshot(enemy.combatant, enemy.entry.name),
      essence: { ...enemy.entry.essence },
      id: enemy.id,
      innatePoison: enemy.entry.innatePoison ? { ...enemy.entry.innatePoison } : null,
    });

    const stateSnapshot = (state) => (state.kind === 'unique'
      ? { ability: state.ability, kind: 'unique' }
      : state.kind === 'transformed'
        ? { kind: 'transformed', ticks: state.ticks, type: state.type }
        : state.kind === 'corrupted'
          ? { kind: 'corrupted', ticks: 0 }
          : { kind: 'blank' });

    // run.rs strike_preview: the base strike's power with the current
    // loadout folded.
    const strikePreview = (state) => {
      const stats = {
        lunar: state.stats.lunar,
        solar: state.stats.solar,
        stability: data.effectiveStabilityWithInnates(
          BASE_STABILITY, defsOf(state.items), defsOf(state.pack), state.innates,
        ),
      };
      const affinity = data.affinityBonus(defsOf(state.items));
      const bonus = data.potencyBonus(defsOf(state.items).concat(defsOf(state.pack)))
        + state.innates.reduce((sum, innate) => sum + innate.potencyPermilles, 0)
        + (affinity ? affinity.potencyPermilles : 0)
        + data.setPotencyBonus(defsOf(state.items))
        + state.potencyBuff;
      return combat.effectivePowerWithItemBonus(BASE_POTENCY, stats, state.state, bonus);
    };

    const getState = () => {
      const fighting = run.phase === 'battle' && run.battle !== null;
      const player = fighting ? run.battle.player : null;
      return {
        acquired: [...run.acquired],
        // The Balanced Alignment fold over the loadout, or null (the same
        // fold strike_preview reads).
        affinity: data.affinityBonus(defsOf(run.items)),
        autobattle: run.autobattle,
        battle: fighting ? {
          designated: run.battle.designatedTarget,
          enemies: run.battle.enemies.map(enemySnapshot),
          over: run.battle.ended ? { result: 'retreated' } : null,
          player: combatantSnapshot(player.combatant, 'player'),
          queuedPotion: run.battle.queuedBeltIndex,
          round: run.battle.round,
          stepping: run.battle.stepping !== null,
        } : null,
        // The last COMPLETED fight (victory/defeat/retreat): {wave,
        // rounds, damageDealt, damageTaken, kills, essenceSolar,
        // essenceLunar} — null before the first completed fight. Damage
        // is direct-strike health damage only (poison ticks excluded).
        battleSummary: run.lastBattle === null
          ? null
          : { ...run.lastBattle },
        belt: run.potions.map((potion) => ({
          blurb: data.potionDefinitions[potion.id].blurb,
          id: potion.id,
          name: data.potionDefinitions[potion.id].name,
        })),
        chances: runChances(run),
        effectiveStability: player
          ? player.stats.stability
          : data.effectiveStabilityWithInnates(BASE_STABILITY, defsOf(run.items), defsOf(run.pack), run.innates),
        health: player ? player.combatant.health.current : run.health,
        innates: run.innates.map((innate) => ({ ...innate })),
        loadout: run.items.map(snapshotItem),
        log: fighting ? run.battle.trace.slice() : run.log.slice(),
        maxHealth: START_HEALTH,
        messages: [...run.messages],
        offers: run.offers ? run.offers.map((offer) => ({
          blurb: offer.blurb,
          name: offer.name,
          rarity: offer.rarity,
          reward: offer.reward.kind === 'item'
            ? { item: snapshotItem(offer.reward.item), kind: 'item' }
            : offer.reward.kind === 'innate'
              ? { innate: { ...offer.reward.innate }, kind: 'innate' }
              : { kind: 'potion', potion: offer.reward.potion },
        })) : null,
        pack: run.pack.map(snapshotItem),
        phase: run.phase,
        potencyBuff: player ? player.potencyBuff : run.potencyBuff,
        retreatSpent: run.retreatSpent,
        seed: run.seed,
        // One row per set with an equipped member (pack never counts):
        // progress, threshold activation, and the bonus strings.
        sets: setProgress(),
        // Cumulative over the run: {battlesWon, retreats, rewardsTaken,
        // rewardsSkipped, damageDealt, damageTaken, kills}.
        sessionTotals: { ...run.sessionTotals },
        solar: player ? player.stats.solar : run.stats.solar,
        lunar: player ? player.stats.lunar : run.stats.lunar,
        stability: BASE_STABILITY,
        state: stateSnapshot(player ? player.state : run.state),
        strikePreview: strikePreview(run),
        wave: run.wave,
        // The formation the player fights NEXT (wave generation is
        // deterministic): the right panel's "incoming" roster. In manage the
        // wave counter already advanced; in reward it has not yet, so the
        // preview targets wave+1 there. wavePreviewFor names the wave the
        // roster describes so consumers never re-derive phase arithmetic.
        // Null while fighting or ended.
        wavePreview: run.phase === 'manage'
          ? data.generateWave(run.wave).enemies.map((enemy) => ({ ...enemy }))
          : run.phase === 'reward'
            ? data.generateWave(run.wave + 1).enemies.map((enemy) => ({ ...enemy }))
            : null,
        wavePreviewFor: run.phase === 'manage' ? run.wave
          : run.phase === 'reward' ? run.wave + 1
            : null,
        weight: {
          carried: data.totalWeight(defsOf(run.items)),
          capacity: data.weightCapacity(BASE_STABILITY),
        },
      };
    };

    // ---- the actions ------------------------------------------------------------

    const actions = {
      chooseReward(offerIndex) {
        if (run.phase !== 'reward') return reject(run, 'there is no reward to choose');
        const offer = run.offers[offerIndex];
        if (!offer) return reject(run, 'no offer at that position');
        const applied = applyChoice(run, offer);
        if (!applied.ok) return reject(run, applied.line);
        run.offers = null;
        run.wave += 1;
        run.phase = 'manage';
        run.sessionTotals.rewardsTaken += 1;
        return ok(run, applied.line);
      },

      skipReward() {
        if (run.phase !== 'reward') return reject(run, 'there is no reward to skip');
        run.offers = null;
        run.wave += 1;
        run.phase = 'manage';
        run.sessionTotals.rewardsSkipped += 1;
        return ok(run, 'you leave the offer behind');
      },

      swap(from, to) {
        if (run.phase !== 'manage') return reject(run, 'the loadout is managed between waves');
        const zones = [from && from.zone, to && to.zone];
        if (zones.some((zone) => zone !== 'pack' && zone !== 'loadout')) {
          return reject(run, 'the zone is pack or loadout');
        }
        const zoneItems = (zone) => (zone === 'pack' ? run.pack : run.items);
        const fromItems = zoneItems(from.zone);
        const toItems = zoneItems(to.zone);
        const fromItem = fromItems[from.index];
        const toItem = toItems[to.index];
        if (!fromItem || !toItem) return reject(run, 'nothing at that position');
        if (from.zone !== to.zone) {
          // The pack item moves into the loadout position and the
          // displaced item takes the pack slot (the pack count is
          // unchanged, so it always fits there). The incoming item must
          // match the position's slot type, fit that slot's capacity
          // (two-handed included), and keep the weight within capacity
          // after the swap.
          const fromPack = from.zone === 'pack';
          const packIndex = fromPack ? from.index : to.index;
          const loadoutIndex = fromPack ? to.index : from.index;
          const packItem = fromPack ? fromItem : toItem;
          const displaced = fromPack ? toItem : fromItem;
          const packDef = data.catalog[packItem.id];
          const displacedDef = data.catalog[displaced.id];
          if (packDef.slot === null) {
            return reject(run, 'no slot — stays carried');
          }
          if (packDef.slot !== displacedDef.slot) {
            return reject(run, 'the slot types differ');
          }
          const without = run.items.filter((_, index) => index !== loadoutIndex);
          const rejection = data.equipRejection(defsOf(without), packDef, run.stats.stability);
          if (rejection) {
            const carried = data.totalWeight(defsOf(without));
            const capacity = data.weightCapacity(run.stats.stability);
            return reject(run, leftBehindReason(
              without,
              rejection,
              carried + data.archetypeWeight(packDef.archetype),
              capacity,
            ));
          }
          run.items[loadoutIndex] = packItem;
          run.pack[packIndex] = displaced;
        } else {
          // Same zone: the positions trade places — slots, occupancy,
          // and weight are unchanged, so the swap always holds.
          fromItems[from.index] = toItem;
          fromItems[to.index] = fromItem;
        }
        const fromName = data.catalog[fromItem.id].name;
        const toName = data.catalog[toItem.id].name;
        return ok(run, `swapped ${fromName} and ${toName}`);
      },

      designate(enemyId) {
        if (run.phase !== 'battle' || !run.battle) return reject(run, 'there is no battle');
        if (run.battle.stepping !== null) return reject(run, 'the round is still in progress');
        if (run.autobattle) return reject(run, 'turn autobattle off to designate a target');
        const enemy = run.battle.enemies.find((foe) => foe.id === enemyId);
        if (!enemy) return reject(run, 'no enemy standing there');
        combat.designate(run.battle, enemyId);
        return ok(run, `designated ${enemy.entry.name}`);
      },

      discard(zone, index) {
        // Manage AND reward: the player must be able to make room while
        // a reward is on screen.
        if (run.phase !== 'manage' && run.phase !== 'reward') {
          return reject(run, 'the loadout is managed between waves');
        }
        if (zone !== 'pack' && zone !== 'loadout') {
          return reject(run, 'the zone is pack or loadout');
        }
        const zoneItems = zone === 'pack' ? run.pack : run.items;
        const item = zoneItems[index];
        if (!item) return reject(run, 'nothing at that position');
        const def = data.catalog[item.id];
        // The item is destroyed outright: its slot position and weight
        // free with it (the reward's "left behind" path's counterpart).
        zoneItems.splice(index, 1);
        return ok(run, `discarded ${def.name}`);
      },

      drink(beltIndex) {
        if (run.phase !== 'battle' || !run.battle) return reject(run, 'there is no battle');
        if (run.battle.stepping !== null) return reject(run, 'the round is still in progress');
        if (run.autobattle) return reject(run, 'turn autobattle off to drink between rounds');
        const potion = run.battle.player.potions[beltIndex];
        const name = potion ? data.potionDefinitions[potion.id].name : 'potion';
        const before = run.battle.player.combatant.health.current;
        if (!combat.drink(run.battle, beltIndex)) return reject(run, 'no potion on the belt there');
        const restored = run.battle.player.combatant.health.current - before;
        return ok(run, restored > 0
          ? `you drink the ${name} — +${restored} health (now ${before + restored})`
          : `you drink the ${name} — the effect lands now`);
      },

      drinkPotion(beltIndex) {
        if (run.phase !== 'manage') return reject(run, 'potions are drunk between waves');
        const { ok: used, line } = usePotion(run, beltIndex);
        return used ? ok(run, line) : reject(run, line);
      },

      equipFromPack(packIndex) {
        if (run.phase !== 'manage') return reject(run, 'the loadout is managed between waves');
        const item = run.pack[packIndex];
        if (!item) return reject(run, 'nothing at that position');
        const def = data.catalog[item.id];
        const rejection = data.equipRejection(defsOf(run.items), def, run.stats.stability);
        if (rejection) return reject(run, equipMoveRejectionMessage(run, def, rejection));
        run.pack.splice(packIndex, 1);
        run.items.push(item);
        return ok(run, `equipped ${itemLine(def, item)}`);
      },

      firePackItem(packIndex) {
        if (run.phase !== 'battle' || !run.battle) return reject(run, 'there is no battle');
        if (run.battle.stepping !== null) return reject(run, 'the round is still in progress');
        if (run.autobattle) return reject(run, 'turn autobattle off to fire carried items');
        if (!combat.usePackItem(run.battle, packIndex)) {
          const item = run.battle.player.pack[packIndex];
          return reject(run, !item
            ? 'no carried item there'
            : 'that carried item has no trigger to fire');
        }
        return ok(run, 'you fire the carried item — the effect lands now');
      },

      newRun(newSeed) {
        run = freshRun(newSeed !== undefined ? Number(newSeed) : run.seed);
        notify();
        return { ok: true, message: `a fresh run begins — wave 1` };
      },

      queuePotion(beltIndex) {
        if (run.phase !== 'battle' || !run.battle) return reject(run, 'there is no battle');
        if (run.battle.stepping !== null) return reject(run, 'the round is still in progress');
        if (!run.autobattle) return reject(run, 'queueing is the autobattle pause-and-queue');
        if (combat.queuePotion(run.battle, beltIndex)) {
          return ok(run, 'potion queued — it applies at the start of your next turn');
        }
        return reject(run, run.battle.queuedPotion !== null
          ? 'a potion is already queued — it applies next turn'
          : 'no potion on the belt there');
      },

      retreat() {
        if (run.phase !== 'battle' || !run.battle) return reject(run, 'there is no battle');
        if (run.battle.stepping !== null) return reject(run, 'the round is still in progress');
        if (run.retreatSpent) {
          return reject(run, 'the retreat is spent — this run has no retreat left');
        }
        run.retreatSpent = true;
        combat.retreat(run.battle);
        // A retreat is a completed fight: its summary and the fight's
        // numbers fold into the session totals like any other.
        const summary = battleSummaryOf(run.battle, run.stats);
        run.lastBattle = summary;
        run.sessionTotals.damageDealt += summary.damageDealt;
        run.sessionTotals.damageTaken += summary.damageTaken;
        run.sessionTotals.kills += summary.kills;
        run.sessionTotals.retreats += 1;
        run.log = run.battle.trace;
        carryBack(run, run.battle);
        run.battle = null;
        // The wave repeats: the index stays put and the same deterministic
        // encounter is re-fought with the attrition it carried out.
        run.phase = 'manage';
        return ok(run, 'you retreat — the wave repeats, its reward forfeit');
      },

      startBattle() {
        return startBattle();
      },

      step() {
        const outcome = step();
        if (outcome.kind === 'noop') return reject(run, outcome.message);
        return outcome;
      },

      toggleAutobattle() {
        if (run.phase !== 'manage') return reject(run, 'the setting is flipped between waves');
        run.autobattle = !run.autobattle;
        return ok(run, `autobattle: ${run.autobattle ? 'on' : 'off'} — ${run.autobattle ? 'combat resolves automatically' : 'combat steps round by round'}`);
      },

      unequipToPack(loadoutIndex) {
        if (run.phase !== 'manage') return reject(run, 'the loadout is managed between waves');
        const item = run.items[loadoutIndex];
        if (!data.canPack(run.pack)) return reject(run, `pack full (${data.packCapacity()}/${data.packCapacity()})`);
        if (!item) return reject(run, 'nothing at that position');
        const def = data.catalog[item.id];
        run.items.splice(loadoutIndex, 1);
        run.pack.push(item);
        return ok(run, `unequipped ${itemLine(def, item)}`);
      },
    };

    return { ...actions, getState, subscribe(fn) { subscribers.add(fn); return () => subscribers.delete(fn); } };
  };

  window.GAME.engine = { createGame };
})();