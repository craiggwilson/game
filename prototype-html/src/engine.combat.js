// Engine lane: the round-based combat core — a port of
// crates/game/src/{battle,combat,rules}.rs.
//
// Battle, BattleCombatant, the incremental step machine, damage math,
// statuses, and the lifecycle ticks. The roll order is pinned exactly:
// per strike — defender dodge → attacker crit (physical only) → attacker
// stun → defender counter; every slot rolls unconditionally (a zero chance
// still consumes the draw). Counters use the phase-entry snapshots, never
// live state.
window.GAME = window.GAME || {};
(function () {
  'use strict';

  const data = window.GAME.data;
  const PLAYER_NAME = 'player';

  // ---- combat.rs: the pure power fold --------------------------------------

  // The combat energy factor in per-mille: positive when focused (signature
  // below stability), negative when unstable, capped.
  const energyFactor = (stats) => {
    const raw = Math.trunc((stats.stability - (stats.solar + stats.lunar)) * 1000 / data.balance.combatFactorDivisor);
    return Math.max(-data.balance.combatFactorCap, Math.min(data.balance.combatFactorCap, raw));
  };

  // Scales a raw stat by a per-mille modifier, rounded to the nearest whole
  // point, clamped to the +/-100% modifier range, floored at zero.
  const scale = (raw, modifierPermille) => {
    const modifier = Math.max(-1000, Math.min(1000, modifierPermille));
    const scaled = Math.trunc((Math.max(0, raw) * (1000 + modifier) + 500) / 1000);
    return Math.max(0, scaled);
  };

  const instability = (stats) => {
    const diff = stats.solar + stats.lunar - stats.stability;
    return diff > 0 ? diff : 0;
  };

  // Effective offensive power with an item's per-mille potency bonus folded
  // into the same modifier as the energy factor and the state bonus.
  const effectivePowerWithItemBonus = (potency, stats, state, itemBonus) => {
    let bonus = 0;
    if (state.kind === 'transformed') bonus = data.balance.transformedPotencyBonus;
    else if (state.kind === 'corrupted') bonus = data.balance.corruptionPotencyPerUnstable * instability(stats);
    return scale(potency, energyFactor(stats) + bonus + itemBonus);
  };

  // The crit's power scaled by the attacker's crit damage bonus with the
  // house rounding: the bonus joins 1000 before the scale.
  const scaleCrit = (power, critDamage) => Math.trunc((power * (1000 + critDamage) + 500) / 1000);

  // ---- rules.rs: the state machine over plain data --------------------------

  const purify = (state) => (state.kind === 'corrupted' ? { kind: 'blank' } : null);

  const purifyEquipped = (state, defs) =>
    (data.carryingPurify(defs) ? purify(state) : null);

  const tickTransformed = (state) => {
    if (state.kind !== 'transformed') return null;
    if (state.ticks > 1) return { kind: 'transformed', type: state.type, ticks: state.ticks - 1 };
    return { kind: 'blank' };
  };

  const isCorruptionRisk = (stats) => {
    const signature = stats.solar + stats.lunar;
    return signature > stats.stability + data.balance.corruptionMargin;
  };

  const corruptionTransition = (state, stats) => {
    if (state.kind === 'blank' && isCorruptionRisk(stats)) return { kind: 'corrupted' };
    if (state.kind === 'corrupted' && !isCorruptionRisk(stats)) return { kind: 'blank' };
    return null;
  };

  const uniquenessTransition = (state, stats, type, ability) => {
    if (state.kind !== 'blank') return null;
    const signature = stats.solar + stats.lunar;
    if (signature < data.balance.uniquenessThreshold) return null;
    if (stats.stability >= data.balance.uniqueStabilityRequirement) {
      return { kind: 'unique', ability };
    }
    return { kind: 'transformed', type, ticks: data.balance.transformedTicks };
  };

  const degradationRate = (stats) =>
    data.balance.corruptionDegradationBase
    + Math.trunc(instability(stats) / data.balance.corruptionDegradationPerUnstable);

  // Permanently degrades every item instance's condition by rate, floored.
  const degradeItems = (items, rate) => {
    for (const item of items) item.condition = Math.max(0, item.condition - rate);
  };

  // Applies an essence reward scaled by the equipped items' effective
  // modifiers; energy never decreases.
  const applyReward = (stats, essence, items) => {
    const modifier = items.reduce((sum, item) => {
      const def = data.catalog[item.id];
      return sum + data.effectiveModifier(def, item.condition);
    }, 0);
    stats.solar = Math.max(0, stats.solar + data.scaledGain(essence.solar, modifier));
    stats.lunar = Math.max(0, stats.lunar + data.scaledGain(essence.lunar, modifier));
  };

  // ---- battle.rs: combatants -------------------------------------------------

  const neutralChances = () => ({ counterChance: 0, critChance: 0, critDamage: 0, dodge: 0, luck: 0, stunChance: 0 });

  const createCombatant = (health, magicalShield, physicalShield, potency) => ({
    attacks: [{ damageType: 'physical', potency }],
    chances: neutralChances(),
    health: { current: health, max: health },
    magicalShield: { current: magicalShield, max: magicalShield },
    physicalShield: { current: physicalShield, max: physicalShield },
    poison: null,
    resistances: data.neutralResistances(),
    stunned: false,
  });

  // Lands one attack: resistance and immunity apply once, up front; physical
  // takes the physical shield, solar/lunar the magical one, poison bypasses
  // both and lands on Health directly.
  const applyDamage = (combatant, damageType, power) => {
    const response = combatant.resistances[damageType];
    const carried = Math.max(0, power);
    const reduced = response.kind === 'immune' ? carried : Math.min(response.amount, carried);
    const reached = power - reduced;
    if (reached <= 0) return { health: 0, shield: 0, power: 0 };
    if (damageType === 'poison') {
      return { health: loseHealth(combatant, reached), shield: 0, power: reached };
    }
    const physical = damageType === 'physical';
    const shield = physical ? combatant.physicalShield : combatant.magicalShield;
    const standing = shield.current;
    const absorbed = Math.min(standing, reached);
    shield.current = standing - absorbed;
    return { health: loseHealth(combatant, reached - absorbed), shield: absorbed, power: reached };
  };

  const loseHealth = (combatant, amount) => {
    const standing = combatant.health.current;
    combatant.health.current = Math.max(0, standing - amount);
    return standing - combatant.health.current;
  };

  // Reapplying never weakens a status already running.
  const applyPoison = (combatant, poison) => {
    const active = combatant.poison;
    combatant.poison = active
      ? { damagePerTick: Math.max(active.damagePerTick, poison.damagePerTick), rounds: Math.max(active.rounds, poison.rounds) }
      : { ...poison };
  };

  // Ticks the poison, spending one round of it; None → null when there was
  // nothing to tick.
  const tickPoison = (combatant) => {
    const status = combatant.poison;
    if (!status) return null;
    combatant.poison = status.rounds - 1 <= 0 ? null : { damagePerTick: status.damagePerTick, rounds: status.rounds - 1 };
    return applyDamage(combatant, 'poison', status.damagePerTick);
  };

  const rebuildShield = (shield, amount) => {
    const standing = shield.current;
    shield.current = Math.min(shield.max, standing + amount);
    return shield.current - standing;
  };

  // ---- battle.rs: the battle ---------------------------------------------------

  // Runtime items are {id, condition} instances; their effects and profile
  // resolve through the catalog at every fold.
  const defsOf = (items) => items.map((item) => data.catalog[item.id]);

  const createBattle = (player, entries, seed) => {
    const battle = {
      designatedTarget: null,
      enemies: entries.map((entry, id) => ({
        combatant: {
          attacks: entry.attacks.map((attack) => ({ ...attack })),
          chances: { ...data.balance.enemyChances },
          health: { current: entry.health, max: entry.health },
          magicalShield: { current: entry.magicalShield, max: entry.magicalShield },
          physicalShield: { current: entry.physicalShield, max: entry.physicalShield },
          poison: null,
          resistances: entry.resistances ?? data.neutralResistances(),
          stunned: false,
        },
        entry,
        id,
      })),
      ended: false,
      player,
      queuedPotion: null,
      queuedBeltIndex: null,
      rng: window.GAME.rng.createRng(seed),
      round: 0,
      stepping: null,
      trace: [],
    };
    // The player's items shape the fight before the first round: item and
    // set resistance bonuses fold into the profile; carried chance effects
    // fold into the player's profile (equipped and packed alike).
    const equipped = defsOf(player.items);
    const carried = defsOf(player.pack);
    data.applyResistance(equipped.concat(carried), player.combatant.resistances);
    data.applyChances(equipped.concat(carried), player.combatant.chances);
    data.applySetResistance(equipped, player.combatant.resistances);
    return battle;
  };

  const cloneState = (state) => ({ ...state });

  const effectiveLoadout = (battle) => battle.player.combatant.attacks
    .concat(data.grantedAttacks(defsOf(battle.player.items).concat(defsOf(battle.player.pack))));

  const potencyModifiers = (battle) => {
    const player = battle.player;
    const affinity = data.affinityBonus(defsOf(player.items));
    return data.potencyBonus(defsOf(player.items).concat(defsOf(player.pack)))
      + player.innates.reduce((sum, innate) => sum + innate.potencyPermilles, 0)
      + (affinity ? affinity.potencyPermilles : 0)
      + data.setPotencyBonus(defsOf(player.items))
      + player.potencyBuff;
  };

  const strikeTarget = (battle) => {
    if (battle.designatedTarget !== null) {
      const index = battle.enemies.findIndex((enemy) => enemy.id === battle.designatedTarget);
      if (index >= 0) return index;
    }
    return battle.enemies.length > 0 ? 0 : null;
  };

  // Applies ONE triggered effect: a rebuild restores the player's targeted
  // shield; a poison application poisons the frontmost surviving enemy.
  const applyTriggeredEffect = (battle, effect) => {
    if (effect.kind === 'rebuildShield') {
      const shield = effect.which === 'magical'
        ? battle.player.combatant.magicalShield
        : battle.player.combatant.physicalShield;
      return { kind: { ...effect }, restored: rebuildShield(shield, effect.amount), target: PLAYER_NAME };
    }
    if (effect.kind === 'applyPoison') {
      const enemy = battle.enemies[0];
      if (!enemy) return null;
      applyPoison(enemy.combatant, effect);
      return { kind: { ...effect }, restored: 0, target: enemy.entry.name };
    }
    return null;
  };

  const conditionHolds = (condition, combatant) => {
    if (!condition || condition.kind !== 'shieldBelow') return true;
    const shield = condition.which === 'magical' ? combatant.magicalShield : combatant.physicalShield;
    return shield.current < condition.threshold;
  };

  const itemPosition = (battle) => {
    const combatant = battle.player.combatant;
    const effects = defsOf(battle.player.items)
      .flatMap((def) => def.effects)
      .filter((effect) => data.isTriggered(effect.kind) && conditionHolds(effect.when, combatant));
    return { p: 'item', effects, next: 0 };
  };

  const volleyPosition = (battle) => ({
    p: 'volley',
    plan: {
      attacks: effectiveLoadout(battle),
      itemBonus: potencyModifiers(battle),
      next: 0,
      stats: { ...battle.player.stats },
      state: cloneState(battle.player.state),
    },
  });

  const counterPlan = (battle) => ({
    attack: effectiveLoadout(battle)[0] ?? null,
    itemBonus: potencyModifiers(battle),
    stats: { ...battle.player.stats },
    state: cloneState(battle.player.state),
  });

  const roundLog = (battle) => ({
    autoDrinks: [],
    dodges: [],
    enemiesRemaining: battle.enemies.length,
    itemTriggers: [],
    playerHealth: battle.player.combatant.health.current,
    playerMagicalShield: battle.player.combatant.magicalShield.current,
    playerPhysicalShield: battle.player.combatant.physicalShield.current,
    queuedDrinks: [],
    round: battle.round,
    signature: battle.player.stats.solar + battle.player.stats.lunar,
    state: cloneState(battle.player.state),
    strikes: [],
    stuns: [],
  });

  const snapshotLog = (battle, log) => {
    log.enemiesRemaining = battle.enemies.length;
    log.playerHealth = battle.player.combatant.health.current;
    log.playerMagicalShield = battle.player.combatant.magicalShield.current;
    log.playerPhysicalShield = battle.player.combatant.physicalShield.current;
    log.signature = battle.player.stats.solar + battle.player.stats.lunar;
    log.state = cloneState(battle.player.state);
  };

  // Advances the player's lifecycle by one round: degrade while corrupted,
  // purify, expire transformations, then uniqueness and corruption.
  const tickState = (player) => {
    const stats = player.stats;
    if (player.state.kind === 'corrupted') {
      degradeItems(player.items, degradationRate(stats));
    }
    const carried = purifyEquipped(player.state, defsOf(player.items).concat(defsOf(player.pack)));
    if (carried) player.state = carried;
    const ticked = tickTransformed(player.state);
    if (ticked) player.state = ticked;
    const type = stats.solar >= stats.lunar ? 'solar' : 'lunar';
    const unique = uniquenessTransition(player.state, stats, type, data.balance.defaultUniqueAbility);
    if (unique) player.state = unique;
    const corrupt = corruptionTransition(player.state, stats);
    if (corrupt) player.state = corrupt;
  };

  const applyPotion = (player, potion) => {
    let restored = 0;
    if (potion.id === 'healing') {
      const health = player.combatant.health;
      const standing = health.current;
      health.current = Math.min(health.max, standing + data.balance.healingPotionRestore);
      restored = health.current - standing;
    } else if (potion.id === 'purifying') {
      const cleansed = purify(player.state);
      if (cleansed) player.state = cleansed;
    } else if (potion.id === 'potency') {
      player.potencyBuff = data.balance.potencyPotionPermilles;
    }
    return { potion: potion.id, restored };
  };

  // Removes every enemy at zero Health, granting each one's essence as it
  // goes; the designation clears once its enemy falls.
  const collectTheFallen = (battle) => {
    const survivors = [];
    const fallen = [];
    for (const enemy of battle.enemies) {
      (enemy.combatant.health.current > 0 ? survivors : fallen).push(enemy);
    }
    battle.enemies = survivors;
    for (const enemy of fallen) {
      applyReward(battle.player.stats, enemy.entry.essence, battle.player.items);
    }
    if (battle.designatedTarget !== null
      && !battle.enemies.some((enemy) => enemy.id === battle.designatedTarget)) {
      battle.designatedTarget = null;
    }
  };

  const consumePotion = (belt, index) => {
    const potion = belt[index];
    if (!potion) return false;
    potion.uses -= 1;
    if (potion.uses <= 0) belt.splice(index, 1);
    return true;
  };

  const shouldAutoDrink = (health, belt, autobattle) => {
    if (!autobattle) return false;
    const carried = belt.some((potion) => potion.id === 'healing');
    return carried && health.current * 1000 < health.max * data.balance.autoDrinkHealthPermilles;
  };

  const findHealing = (belt) => belt.findIndex((potion) => potion.id === 'healing');

  // ---- the step machine ------------------------------------------------------

  const step = (battle) => {
    const stepping = battle.stepping ?? openRound(battle);
    for (;;) {
      const position = stepping.position;
      // Round close returns directly: its outcome is not an exchange, and
      // closeRound clears the machine (Rust's step returns at Close).
      if (position.p === 'close') return closeRound(battle, stepping);
      stepping.position = { p: 'close' };
      const event = advance(battle, position, stepping);
      if (event) {
        battle.stepping = stepping;
        return { kind: 'exchange', event };
      }
    }
  };

  const openRound = (battle) => {
    battle.round += 1;
    return { log: roundLog(battle), playerCounter: null, position: { p: 'poison', idx: 0 } };
  };

  const closeRound = (battle, stepping) => {
    const cleared = battle.enemies.length === 0;
    const fallen = battle.player.combatant.health.current <= 0;
    if (!fallen) tickState(battle.player);
    snapshotLog(battle, stepping.log);
    battle.trace.push(stepping.log);
    battle.stepping = null;
    let outcome;
    if (cleared) outcome = 'victory';
    else if (fallen) outcome = 'defeat';
    else if (battle.round >= data.balance.maxBattleRounds) outcome = 'stalemate';
    else outcome = 'ongoing';
    return { kind: 'roundComplete', outcome };
  };

  const advance = (battle, position, stepping) => {
    switch (position.p) {
      case 'poison': return advancePoison(battle, position.idx, stepping);
      case 'item': return advanceItem(battle, position.effects, position.next, stepping);
      case 'queuedPotion': return advanceQueuedPotion(battle, stepping);
      case 'volley': return advanceVolley(battle, position.plan, stepping);
      case 'volleyStun': return advanceVolleyStun(battle, position.plan, position.foe, position.target, stepping);
      case 'volleyCounter': return advanceVolleyCounter(battle, position.plan, position.foe, position.target, stepping);
      case 'autoDrink': return advanceAutoDrink(battle, stepping);
      case 'enemy': return advanceEnemy(battle, position.foe, position.strike, stepping);
      case 'enemyStun': return advanceEnemyStun(battle, position.foe, position.strike, stepping);
      case 'enemyCounter': return advanceEnemyCounter(battle, position.foe, position.strike, stepping);
      default: throw new Error(`unknown step position: ${position.p}`);
    }
  };

  const advancePoison = (battle, idx, stepping) => {
    if (idx > battle.enemies.length) {
      collectTheFallen(battle);
      stepping.position = itemPosition(battle);
      return null;
    }
    stepping.position = { p: 'poison', idx: idx + 1 };
    return stepPoison(battle, idx, stepping.log);
  };

  const stepPoison = (battle, idx, log) => {
    if (idx === 0) {
      const report = tickPoison(battle.player.combatant);
      if (!report) return null;
      const strike = { crit: false, damage: report, damageType: 'poison', source: PLAYER_NAME, target: PLAYER_NAME };
      log.strikes.push(strike);
      return { type: 'strike', ...strike };
    }
    const foe = battle.enemies[idx - 1];
    if (!foe) return null;
    const report = tickPoison(foe.combatant);
    if (!report) return null;
    const strike = { crit: false, damage: report, damageType: 'poison', source: foe.entry.name, target: foe.entry.name };
    log.strikes.push(strike);
    return { type: 'strike', ...strike };
  };

  const advanceItem = (battle, effects, next, stepping) => {
    const effect = effects[next];
    if (!effect) {
      stepping.position = { p: 'queuedPotion' };
      return null;
    }
    stepping.position = { p: 'item', effects, next: next + 1 };
    const trigger = applyTriggeredEffect(battle, effect);
    if (trigger) {
      stepping.log.itemTriggers.push(trigger);
      return { type: 'itemTrigger', ...trigger };
    }
    return null;
  };

  const advanceQueuedPotion = (battle, stepping) => {
    const potion = battle.queuedPotion;
    if (!potion) {
      stepping.position = volleyEntry(battle);
      return null;
    }
    battle.queuedPotion = null;
    battle.queuedBeltIndex = null;
    const drink = applyPotion(battle.player, potion);
    stepping.log.queuedDrinks.push(drink);
    stepping.position = volleyEntry(battle);
    return { type: 'queuedDrink', ...drink };
  };

  // A stunned player holds its volley: the skip consumes the stun and logs
  // nothing.
  const volleyEntry = (battle) => {
    if (battle.player.combatant.stunned) {
      battle.player.combatant.stunned = false;
      return afterVolley(battle);
    }
    return volleyPosition(battle);
  };

  const advanceVolley = (battle, plan, stepping) => {
    const attack = plan.attacks[plan.next];
    if (!attack) {
      stepping.position = afterVolley(battle);
      return null;
    }
    const target = strikeTarget(battle);
    if (target === null) {
      stepping.position = afterVolley(battle);
      return null;
    }
    const foe = battle.enemies[target];
    if (!foe) {
      stepping.position = afterVolley(battle);
      return null;
    }
    const targetName = foe.entry.name;
    // The defender's dodge slot rolls first; a nullified strike rolls
    // nothing further.
    if (battle.rng.roll(foe.combatant.chances.dodge)) {
      const dodge = { attacker: PLAYER_NAME, victim: targetName };
      stepping.log.dodges.push(dodge);
      plan.next += 1;
      stepping.position = afterVolleyAttack(battle, plan);
      return { type: 'dodge', ...dodge };
    }
    const [power, crit] = volleyPower(battle, plan, attack);
    const damage = applyDamage(foe.combatant, attack.damageType, power);
    // Re-check the formation after every attack so a kill retargets the
    // next one.
    const foeId = battle.enemies[target] ? battle.enemies[target].id : 0;
    collectTheFallen(battle);
    const strike = { crit, damage, damageType: attack.damageType, source: PLAYER_NAME, target: targetName };
    stepping.log.strikes.push(strike);
    plan.next += 1;
    stepping.position = battle.enemies.some((enemy) => enemy.id === foeId)
      ? { p: 'volleyStun', plan, foe: target, target: strike.target }
      : afterVolleyAttack(battle, plan);
    return { type: 'strike', ...strike };
  };

  // The attacker's crit slot: physical strikes only, and the roll happens
  // whatever the chance.
  const volleyPower = (battle, plan, attack) => {
    const power = effectivePowerWithItemBonus(attack.potency, plan.stats, plan.state, plan.itemBonus);
    const crit = attack.damageType === 'physical'
      && battle.rng.roll(battle.player.combatant.chances.critChance);
    return [crit ? scaleCrit(power, battle.player.combatant.chances.critDamage) : power, crit];
  };

  const advanceVolleyStun = (battle, plan, foe, target, stepping) => {
    stepping.position = { p: 'volleyCounter', plan, foe, target };
    if (battle.rng.roll(battle.player.combatant.chances.stunChance)) {
      const struck = battle.enemies[foe];
      if (struck) struck.combatant.stunned = true;
      const stun = { target };
      stepping.log.stuns.push(stun);
      return { type: 'stun', ...stun };
    }
    return null;
  };

  const advanceVolleyCounter = (battle, plan, foe, target, stepping) => {
    const struck = battle.enemies[foe];
    const counterChance = struck ? struck.combatant.chances.counterChance : 0;
    if (!battle.rng.roll(counterChance)) {
      stepping.position = afterVolleyAttack(battle, plan);
      return null;
    }
    // The enemy's counter is its own attacking strike, rolling nothing of
    // its own (counters never chain).
    const counter = struck ? struck.combatant.attacks[0] : null;
    if (!counter) {
      stepping.position = afterVolleyAttack(battle, plan);
      return null;
    }
    const damage = applyDamage(battle.player.combatant, counter.damageType, counter.potency);
    const strike = { crit: false, damage, damageType: counter.damageType, source: target, target: PLAYER_NAME };
    stepping.log.strikes.push(strike);
    stepping.position = battle.player.combatant.health.current <= 0
      ? { p: 'close' }
      : afterVolleyAttack(battle, plan);
    return { type: 'strike', ...strike };
  };

  const advanceAutoDrink = (battle, stepping) => {
    let drunk = null;
    const player = battle.player;
    if (shouldAutoDrink(player.combatant.health, player.potions, player.autobattle)) {
      const index = findHealing(player.potions);
      if (index >= 0) {
        const health = player.combatant.health;
        const standing = health.current;
        health.current = Math.min(health.max, standing + data.balance.healingPotionRestore);
        consumePotion(player.potions, index);
        drunk = { restored: health.current - standing };
      }
    }
    // The entry also freezes the player's counter snapshot.
    stepping.playerCounter = counterPlan(battle);
    stepping.position = { p: 'enemy', foe: 0, strike: 0 };
    if (drunk) {
      stepping.log.autoDrinks.push(drunk);
      return { type: 'autoDrink', ...drunk };
    }
    return null;
  };

  const advanceEnemy = (battle, foe, strike, stepping) => {
    const enemy = battle.enemies[foe];
    if (!enemy) {
      stepping.position = nextFoe(battle, foe);
      return null;
    }
    // A stunned enemy holds its strike: the skip consumes the stun and
    // logs nothing.
    if (enemy.combatant.stunned) {
      enemy.combatant.stunned = false;
      stepping.position = nextFoe(battle, foe);
      return null;
    }
    const attackCount = enemy.combatant.attacks.length;
    const name = enemy.entry.name;
    const critChance = enemy.combatant.chances.critChance;
    const innatePoison = enemy.entry.innatePoison;
    const attacking = enemy.combatant.attacks[strike];
    if (!attacking) {
      if (innatePoison) applyPoison(battle.player.combatant, innatePoison);
      stepping.position = nextFoe(battle, foe);
      return null;
    }
    // The defender's (the player's) dodge slot rolls first.
    if (battle.rng.roll(battle.player.combatant.chances.dodge)) {
      const dodge = { attacker: name, victim: PLAYER_NAME };
      stepping.log.dodges.push(dodge);
      landLastStrikePoison(strike, attackCount, innatePoison, battle);
      stepping.position = afterEnemyStrike(battle, foe, strike);
      return { type: 'dodge', ...dodge };
    }
    // The attacker's crit slot: physical strikes only.
    const crit = attacking.damageType === 'physical' && battle.rng.roll(critChance);
    const power = crit ? scaleCrit(attacking.potency, enemy.combatant.chances.critDamage) : attacking.potency;
    const damage = applyDamage(battle.player.combatant, attacking.damageType, power);
    const landed = { crit, damage, damageType: attacking.damageType, source: name, target: PLAYER_NAME };
    stepping.log.strikes.push(landed);
    landLastStrikePoison(strike, attackCount, innatePoison, battle);
    stepping.position = battle.player.combatant.health.current <= 0
      ? afterEnemyStrike(battle, foe, strike)
      : { p: 'enemyStun', foe, strike };
    return { type: 'strike', ...landed };
  };

  const landLastStrikePoison = (strike, attackCount, innatePoison, battle) => {
    if (strike + 1 === attackCount && innatePoison) {
      applyPoison(battle.player.combatant, innatePoison);
    }
  };

  const advanceEnemyStun = (battle, foe, strike, stepping) => {
    const enemy = battle.enemies[foe];
    const stunChance = enemy ? enemy.combatant.chances.stunChance : 0;
    stepping.position = { p: 'enemyCounter', foe, strike };
    if (battle.rng.roll(stunChance)) {
      battle.player.combatant.stunned = true;
      const stun = { target: PLAYER_NAME };
      stepping.log.stuns.push(stun);
      return { type: 'stun', ...stun };
    }
    return null;
  };

  const advanceEnemyCounter = (battle, foe, strike, stepping) => {
    if (!battle.rng.roll(battle.player.combatant.chances.counterChance)) {
      stepping.position = afterEnemyStrike(battle, foe, strike);
      return null;
    }
    // The counter rides the phase-entry snapshot: a kill mid-phase cannot
    // color it.
    const plan = stepping.playerCounter;
    if (!plan || !plan.attack) {
      stepping.position = afterEnemyStrike(battle, foe, strike);
      return null;
    }
    const enemy = battle.enemies[foe];
    if (!enemy) {
      stepping.position = afterEnemyStrike(battle, foe, strike);
      return null;
    }
    const targetName = enemy.entry.name;
    const foeId = enemy.id;
    const power = effectivePowerWithItemBonus(plan.attack.potency, plan.stats, plan.state, plan.itemBonus);
    const damage = applyDamage(enemy.combatant, plan.attack.damageType, power);
    collectTheFallen(battle);
    const counter = { crit: false, damage, damageType: plan.attack.damageType, source: PLAYER_NAME, target: targetName };
    stepping.log.strikes.push(counter);
    stepping.position = battle.enemies.some((foeStanding) => foeStanding.id === foeId)
      ? afterEnemyStrike(battle, foe, strike)
      : (foe < battle.enemies.length
        ? { p: 'enemy', foe, strike: 0 }
        : { p: 'close' });
    return { type: 'strike', ...counter };
  };

  const afterEnemyStrike = (battle, foe, strike) => {
    const enemy = battle.enemies[foe];
    const attackCount = enemy ? enemy.combatant.attacks.length : 0;
    if (strike + 1 < attackCount) return { p: 'enemy', foe, strike: strike + 1 };
    return nextFoe(battle, foe);
  };

  const nextFoe = (battle, foe) => (
    foe + 1 < battle.enemies.length
      ? { p: 'enemy', foe: foe + 1, strike: 0 }
      : { p: 'close' }
  );

  const afterVolley = (battle) => (
    battle.enemies.length === 0 ? { p: 'close' } : { p: 'autoDrink' }
  );

  const afterVolleyAttack = (battle, plan) => (
    plan.next >= plan.attacks.length
      ? afterVolley(battle)
      : { p: 'volley', plan }
  );

  // ---- the battle's agency seams ----------------------------------------------

  const designate = (battle, id) => { battle.designatedTarget = id; };
  const clearDesignation = (battle) => { battle.designatedTarget = null; };

  const drink = (battle, index) => {
    const potion = battle.player.potions[index];
    if (!potion) return false;
    consumePotion(battle.player.potions, index);
    applyPotion(battle.player, { ...potion });
    return true;
  };

  const queuePotion = (battle, index) => {
    if (battle.queuedPotion) return false;
    const potion = battle.player.potions[index];
    if (!potion) return false;
    consumePotion(battle.player.potions, index);
    battle.queuedPotion = { ...potion };
    battle.queuedBeltIndex = index;
    return true;
  };

  const retreat = (battle) => {
    battle.designatedTarget = null;
    battle.queuedPotion = null;
    battle.queuedBeltIndex = null;
    battle.ended = true;
  };

  const usePackItem = (battle, index) => {
    const item = battle.player.pack[index];
    if (!item) return false;
    const def = data.catalog[item.id];
    // The effect's condition does not gate active use.
    const firing = def.effects.filter((effect) => data.isTriggered(effect.kind));
    if (firing.length === 0) return false;
    for (const effect of firing) applyTriggeredEffect(battle, effect);
    return true;
  };

  const resolveRound = (battle) => {
    for (;;) {
      const outcome = step(battle);
      if (outcome.kind === 'roundComplete') return outcome.outcome;
    }
  };

  const resolve = (battle) => {
    let outcome = 'stalemate';
    while (battle.round < data.balance.maxBattleRounds) {
      outcome = resolveRound(battle);
      if (outcome !== 'ongoing') break;
    }
    return outcome;
  };

  window.GAME.combat = {
    applyDamage,
    createBattle,
    createCombatant,
    designate,
    drink,
    effectivePowerWithItemBonus,
    queuePotion,
    retreat,
    scaleCrit,
    step,
    usePackItem,
  };
})();