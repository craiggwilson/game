// Engine lane: the static data layer and the pure folds over it — a port of
// crates/game/src/{balance,items,itemization,catalog,wave,potions,reward}.rs.
//
// Everything here is data plus pure functions over plain data: no RNG state,
// no DOM, no side effects. Effects carry a `when` condition gate (always
// null in the current catalog) so condition-gated effects port 1:1.
window.GAME = window.GAME || {};
(function () {
  'use strict';

  // ---- balance.rs -------------------------------------------------------

  const balance = {
    autoDrinkHealthPermilles: 300,
    artifactPressure: 10,
    artifactStability: -6,
    artifactWeight: 2,
    balancedAlignmentPermilles: 150,
    baseWeightCapacity: 10,
    baseStabilityPerCapacity: 10,
    battleStartMagicalShield: 8,
    battleStartPhysicalShield: 8,
    battleStartHealth: 30,
    blightboundPotencyPermilles: 150,
    cinderfallPotencyPermilles: 180,
    combatFactorCap: 250,
    combatFactorDivisor: 50,
    corruptionDegradationBase: 1,
    corruptionDegradationPerUnstable: 10,
    corruptionMargin: 20,
    corruptionPotencyPerUnstable: 10,
    defaultEnemyEssence: { solar: 6, lunar: 3 },
    defaultResistance: 0,
    defaultUniqueAbility: 'Uniqueness',
    deepSeaStability: 8,
    emberguardResistance: 3,
    enemyChances: { counterChance: 10, critChance: 20, critDamage: 150, dodge: 20, luck: 0, stunChance: 10 },
    healingPotionRestore: 20,
    innatePotencyPermilles: 100,
    innateStability: 8,
    luckWeightDivisor: 100,
    magicPressure: 4,
    magicStability: 0,
    magicWeight: 1,
    maxBattleRounds: 40,
    maxCritDamagePermilles: 500,
    maxItemPotencyPermilles: 500,
    massiveRiftPotencyPermilles: 200,
    minEffectiveStability: 0,
    moonveilResistance: 3,
    offerWeightCommon: 6,
    offerWeightRare: 1,
    offerWeightUncommon: 3,
    PetrificantResistance: 4,
    physicalPressure: 0,
    physicalStability: 5,
    physicalWeight: 3,
    poisonDamagePerTick: 2,
    poisonRounds: 3,
    potionBeltCapacity: 3,
    potencyPotionPermilles: 200,
    rewardInnateEvery: 2,
    rewardMilestoneEvery: 5,
    rewardOfferCount: 3,
    shardEvery: 4,
    shardFirstDrop: 8,
    stillwaterStability: 7,
    transformedPotencyBonus: 500,
    transformedTicks: 3,
    uniquenessThreshold: 100,
    uniqueStabilityRequirement: 60,
    venomsoakPotencyPermilles: 150,
    waveBaseGroup: 1,
    waveBaseHealth: 14,
    waveBaseLunar: 3,
    waveBasePotency: 3,
    waveBaseShield: 8,
    waveBaseSolar: 6,
    waveGroupStep: 2,
    waveHealthPerWave: 1,
    waveLunarEvery: 3,
    waveMaxGroup: 3,
    wavePotencyEvery: 7,
    waveShieldEvery: 4,
    waveSolarEvery: 2,
  };

  const archetypeStability = (archetype) =>
    archetype === 'physical' ? balance.physicalStability
      : archetype === 'magic' ? balance.magicStability
      : balance.artifactStability;
  const archetypeWeight = (archetype) =>
    archetype === 'physical' ? balance.physicalWeight
      : archetype === 'magic' ? balance.magicWeight
      : balance.artifactWeight;
  const weightCapacity = (baseStability) =>
    balance.baseWeightCapacity + Math.trunc(baseStability / balance.baseStabilityPerCapacity);
  const slotCapacity = (slot) => (slot === 'hand' || slot === 'ring' ? 2 : 1);
  const packCapacity = () => 4;

  // ---- catalog.rs: the named sets ---------------------------------------

  // Threshold 2 sets grant a bonus; single-item sets (threshold 0) carry
  // none — the member's own effects are the set's power.
  const sets = {
    blightbound: { id: 'blightbound', name: 'Blightbound', threshold: 2, bonus: { kind: 'potency', amount: balance.blightboundPotencyPermilles } },
    cinderfallPact: { id: 'cinderfallPact', name: 'Cinderfall Pact', threshold: 2, bonus: { kind: 'potency', amount: balance.cinderfallPotencyPermilles } },
    deepSea: { id: 'deepSea', name: 'Deep Sea Connection', threshold: 2, bonus: { kind: 'stability', amount: balance.deepSeaStability } },
    emberguardAegis: { id: 'emberguardAegis', name: 'Emberguard Aegis', threshold: 2, bonus: { kind: 'resistance', amount: balance.emberguardResistance, damageType: 'solar' } },
    era1Keystone: { id: 'era1Keystone', name: 'Era 1 Keystone', threshold: 0, bonus: null },
    era4Fang: { id: 'era4Fang', name: 'Era 4 Fang', threshold: 0, bonus: null },
    era6Relics: { id: 'era6Relics', name: 'Era 6 Relics', threshold: 0, bonus: null },
    era6Remedy: { id: 'era6Remedy', name: 'Era 6 Remedy', threshold: 0, bonus: null },
    era7Sunfire: { id: 'era7Sunfire', name: 'Era 7 Sunfire', threshold: 0, bonus: null },
    era8Tideheart: { id: 'era8Tideheart', name: 'Era 8 Tideheart', threshold: 0, bonus: null },
    era9Moonglass: { id: 'era9Moonglass', name: 'Era 9 Moonglass', threshold: 0, bonus: null },
    massiveRift: { id: 'massiveRift', name: 'Massive Rift', threshold: 2, bonus: { kind: 'potency', amount: balance.massiveRiftPotencyPermilles } },
    moonveilWards: { id: 'moonveilWards', name: 'Moonveil Wards', threshold: 2, bonus: { kind: 'resistance', amount: balance.moonveilResistance, damageType: 'lunar' } },
    petrificant: { id: 'petrificant', name: 'Petrificant Guard', threshold: 2, bonus: { kind: 'resistance', amount: balance.PetrificantResistance, damageType: 'physical' } },
    riftheart: { id: 'riftheart', name: 'Riftheart', threshold: 0, bonus: null },
    singularity: { id: 'singularity', name: 'Singularity', threshold: 0, bonus: null },
    stillwaterVigil: { id: 'stillwaterVigil', name: 'Stillwater Vigil', threshold: 2, bonus: { kind: 'stability', amount: balance.stillwaterStability } },
    venomsoakRegalia: { id: 'venomsoakRegalia', name: 'Venomsoak Regalia', threshold: 2, bonus: { kind: 'potency', amount: balance.venomsoakPotencyPermilles } },
  };

  // The fold's stable iteration order (catalog.rs ALL_SETS).
  const allSets = Object.keys(sets);

  // ---- reward.rs: the item catalog ---------------------------------------

  const effect = (kind, extra) => ({ kind, when: null, ...extra });
  const grantSolar = (potency) => effect('grantAttack', { damageType: 'solar', potency });
  const grantLunar = (potency) => effect('grantAttack', { damageType: 'lunar', potency });
  const poison = (damagePerTick, rounds) => effect('applyPoison', { damagePerTick, rounds });
  const resist = (damageType, amount) => effect('resist', { damageType, amount });

  // Every catalog entry. `id` is the stable identity; name/blurb/slot/etc.
  // resolve from here at snapshot time (components.rs Item + reward.rs).
  const catalog = {
    'iron-sword': { id: 'iron-sword', name: 'Iron Sword', blurb: '+15% attack potency', rarity: 'common', archetype: 'physical', slot: 'hand', twoHanded: true, energyModifier: 0, set: 'massiveRift', effects: [effect('potency', { amount: 150 })] },
    'arcane-focus': { id: 'arcane-focus', name: 'Arcane Focus', blurb: 'grants a solar strike', rarity: 'common', archetype: 'magic', slot: 'hand', twoHanded: false, energyModifier: 20, set: 'massiveRift', effects: [grantSolar(6)] },
    'rift-edge': { id: 'rift-edge', name: 'Rift Edge', blurb: 'grants a solar strike', rarity: 'common', archetype: 'physical', slot: 'hand', twoHanded: false, energyModifier: 0, set: 'massiveRift', effects: [grantSolar(8)] },
    'lunar-signet': { id: 'lunar-signet', name: 'Lunar Signet', blurb: 'grants a lunar strike', rarity: 'common', archetype: 'magic', slot: 'ring', twoHanded: false, energyModifier: 0, set: 'massiveRift', effects: [grantLunar(5)] },
    'venom-vial': { id: 'venom-vial', name: 'Venom Vial', blurb: 'poisons the front enemy', rarity: 'common', archetype: 'magic', slot: 'hand', twoHanded: false, energyModifier: 0, set: 'blightbound', effects: [poison(balance.poisonDamagePerTick, balance.poisonRounds)] },
    'abyssal-charm': { id: 'abyssal-charm', name: 'Abyssal Charm', blurb: '+3 stability', rarity: 'common', archetype: 'magic', slot: null, twoHanded: false, energyModifier: 0, set: 'deepSea', effects: [effect('stability', { amount: 3 })] },
    'petrified-plate': { id: 'petrified-plate', name: 'Petrified Plate', blurb: '+2 physical resistance', rarity: 'common', archetype: 'physical', slot: 'body', twoHanded: false, energyModifier: 0, set: 'petrificant', effects: [resist('physical', 2)] },
    'granite-signet': { id: 'granite-signet', name: 'Granite Signet', blurb: '+2 physical resistance', rarity: 'common', archetype: 'physical', slot: 'ring', twoHanded: false, energyModifier: 0, set: 'petrificant', effects: [resist('physical', 2)] },
    plaguecharm: { id: 'plaguecharm', name: 'Plaguecharm', blurb: 'poisons the front enemy', rarity: 'common', archetype: 'magic', slot: null, twoHanded: false, energyModifier: 0, set: 'blightbound', effects: [poison(balance.poisonDamagePerTick - 1, balance.poisonRounds)] },
    'cinderfall-edge': { id: 'cinderfall-edge', name: 'Cinderfall Edge', blurb: 'grants a solar strike', rarity: 'common', archetype: 'physical', slot: 'hand', twoHanded: false, energyModifier: 0, set: 'cinderfallPact', effects: [grantSolar(7)] },
    'cindertouch-charm': { id: 'cindertouch-charm', name: 'Cindertouch Charm', blurb: '+8% attack potency', rarity: 'common', archetype: 'magic', slot: null, twoHanded: false, energyModifier: 0, set: 'cinderfallPact', effects: [effect('potency', { amount: 80 })] },
    'moonveil-plate': { id: 'moonveil-plate', name: 'Moonveil Plate', blurb: '+2 lunar resistance', rarity: 'common', archetype: 'physical', slot: 'body', twoHanded: false, energyModifier: 0, set: 'moonveilWards', effects: [resist('lunar', 2)] },
    'veiled-signet': { id: 'veiled-signet', name: 'Veiled Signet', blurb: '+2 lunar resistance', rarity: 'common', archetype: 'physical', slot: 'ring', twoHanded: false, energyModifier: 0, set: 'moonveilWards', effects: [resist('lunar', 2)] },
    'nightsky-helm': { id: 'nightsky-helm', name: 'Nightsky Helm', blurb: '+2 lunar resistance', rarity: 'common', archetype: 'physical', slot: 'helmet', twoHanded: false, energyModifier: 0, set: 'moonveilWards', effects: [resist('lunar', 2)] },
    'moonmist-charm': { id: 'moonmist-charm', name: 'Moonmist Charm', blurb: '+1 lunar resistance', rarity: 'common', archetype: 'magic', slot: null, twoHanded: false, energyModifier: 0, set: 'moonveilWards', effects: [resist('lunar', 1)] },
    'stillwater-signet': { id: 'stillwater-signet', name: 'Stillwater Signet', blurb: '+4 stability', rarity: 'common', archetype: 'magic', slot: 'ring', twoHanded: false, energyModifier: 0, set: 'stillwaterVigil', effects: [effect('stability', { amount: 4 })] },
    'calmstone-boots': { id: 'calmstone-boots', name: 'Calmstone Boots', blurb: '+3 stability', rarity: 'common', archetype: 'physical', slot: 'boots', twoHanded: false, energyModifier: 0, set: 'stillwaterVigil', effects: [effect('stability', { amount: 3 })] },
    'still-charm': { id: 'still-charm', name: 'Still Charm', blurb: '+2 stability', rarity: 'common', archetype: 'magic', slot: null, twoHanded: false, energyModifier: 0, set: 'stillwaterVigil', effects: [effect('stability', { amount: 2 })] },
    adderfocus: { id: 'adderfocus', name: 'Adderfocus', blurb: 'poisons the front enemy', rarity: 'common', archetype: 'magic', slot: 'hand', twoHanded: false, energyModifier: 0, set: 'venomsoakRegalia', effects: [poison(2, 3)] },
    'cinderward-signet': { id: 'cinderward-signet', name: 'Cinderward Signet', blurb: '+2 solar resistance', rarity: 'common', archetype: 'physical', slot: 'ring', twoHanded: false, energyModifier: 0, set: 'emberguardAegis', effects: [resist('solar', 2)] },
    'emberward-charm': { id: 'emberward-charm', name: 'Emberward Charm', blurb: '+1 solar resistance', rarity: 'common', archetype: 'magic', slot: null, twoHanded: false, energyModifier: 0, set: 'emberguardAegis', effects: [resist('solar', 1)] },
    wardstone: { id: 'wardstone', name: 'Wardstone', blurb: '+3 physical resistance', rarity: 'uncommon', archetype: 'physical', slot: 'necklace', twoHanded: false, energyModifier: 0, set: 'petrificant', effects: [resist('physical', 3)] },
    lodestone: { id: 'lodestone', name: 'Lodestone', blurb: '+10 stability', rarity: 'uncommon', archetype: 'physical', slot: 'body', twoHanded: false, energyModifier: 0, set: 'deepSea', effects: [effect('stability', { amount: 10 })] },
    'tidebound-ring': { id: 'tidebound-ring', name: 'Tidebound Ring', blurb: '+5 stability', rarity: 'uncommon', archetype: 'magic', slot: 'ring', twoHanded: false, energyModifier: 0, set: 'deepSea', effects: [effect('stability', { amount: 5 })] },
    'stonebound-charm': { id: 'stonebound-charm', name: 'Stonebound Charm', blurb: '+3 physical resistance', rarity: 'uncommon', archetype: 'physical', slot: null, twoHanded: false, energyModifier: 0, set: 'petrificant', effects: [resist('physical', 3)] },
    'blight-ring': { id: 'blight-ring', name: 'Blight Ring', blurb: 'poisons the front enemy', rarity: 'uncommon', archetype: 'magic', slot: 'ring', twoHanded: false, energyModifier: 0, set: 'blightbound', effects: [poison(balance.poisonDamagePerTick + 1, balance.poisonRounds)] },
    'era-6-elixir': { id: 'era-6-elixir', name: 'Era 6 Elixir', blurb: 'purifies corruption', rarity: 'uncommon', archetype: 'magic', slot: 'ring', twoHanded: false, energyModifier: 0, set: 'era6Relics', effects: [effect('purify')] },
    'deep-sea-charm': { id: 'deep-sea-charm', name: 'Deep Sea Charm', blurb: '+6 stability', rarity: 'uncommon', archetype: 'magic', slot: null, twoHanded: false, energyModifier: 0, set: 'deepSea', effects: [effect('stability', { amount: 6 })] },
    'riftwrath-focus': { id: 'riftwrath-focus', name: 'Riftwrath Focus', blurb: 'grants a potent solar strike', rarity: 'uncommon', archetype: 'magic', slot: 'hand', twoHanded: false, energyModifier: 0, set: 'massiveRift', effects: [grantSolar(10)] },
    'emberlash-focus': { id: 'emberlash-focus', name: 'Emberlash Focus', blurb: 'grants a solar strike', rarity: 'uncommon', archetype: 'magic', slot: 'hand', twoHanded: false, energyModifier: 0, set: 'cinderfallPact', effects: [grantSolar(9)] },
    'emberwrath-sigil': { id: 'emberwrath-sigil', name: 'Emberwrath Sigil', blurb: '+12% attack potency', rarity: 'uncommon', archetype: 'magic', slot: 'body', twoHanded: false, energyModifier: 0, set: 'cinderfallPact', effects: [effect('potency', { amount: 120 })] },
    'ashen-signet': { id: 'ashen-signet', name: 'Ashen Signet', blurb: 'grants a solar strike', rarity: 'uncommon', archetype: 'magic', slot: 'ring', twoHanded: false, energyModifier: 0, set: 'cinderfallPact', effects: [grantSolar(5)] },
    'umbral-wardstone': { id: 'umbral-wardstone', name: 'Umbral Wardstone', blurb: '+3 lunar resistance', rarity: 'uncommon', archetype: 'physical', slot: 'necklace', twoHanded: false, energyModifier: 0, set: 'moonveilWards', effects: [resist('lunar', 3)] },
    'vigil-plate': { id: 'vigil-plate', name: 'Vigil Plate', blurb: '+6 stability', rarity: 'uncommon', archetype: 'physical', slot: 'body', twoHanded: false, energyModifier: 0, set: 'stillwaterVigil', effects: [effect('stability', { amount: 6 })] },
    'purifying-locket': { id: 'purifying-locket', name: 'Purifying Locket', blurb: 'purifies corruption', rarity: 'uncommon', archetype: 'magic', slot: 'necklace', twoHanded: false, energyModifier: 0, set: 'stillwaterVigil', effects: [effect('purify')] },
    'regal-venom': { id: 'regal-venom', name: 'Regal Venom', blurb: 'poisons the front enemy', rarity: 'uncommon', archetype: 'magic', slot: 'hand', twoHanded: false, energyModifier: 0, set: 'venomsoakRegalia', effects: [poison(3, 4)] },
    'venomsoak-band': { id: 'venomsoak-band', name: 'Venomsoak Band', blurb: 'poisons the front enemy', rarity: 'uncommon', archetype: 'magic', slot: 'ring', twoHanded: false, energyModifier: 0, set: 'venomsoakRegalia', effects: [poison(3, 3)] },
    'toadstone-sigil': { id: 'toadstone-sigil', name: 'Toadstone Sigil', blurb: 'poisons the front enemy', rarity: 'uncommon', archetype: 'magic', slot: 'body', twoHanded: false, energyModifier: 0, set: 'venomsoakRegalia', effects: [poison(2, 4)] },
    'emberguard-plate': { id: 'emberguard-plate', name: 'Emberguard Plate', blurb: '+2 solar resistance', rarity: 'uncommon', archetype: 'physical', slot: 'body', twoHanded: false, energyModifier: 0, set: 'emberguardAegis', effects: [resist('solar', 2)] },
    'aegis-of-embers': { id: 'aegis-of-embers', name: 'Aegis of Embers', blurb: 'rebuilds the physical shield', rarity: 'uncommon', archetype: 'artifact', slot: 'hand', twoHanded: false, energyModifier: 0, set: 'emberguardAegis', effects: [effect('rebuildShield', { amount: 4, which: 'physical' })] },
    // The Rare tier: the two powerhouses plus the chance batch.
    'chaos-orb': { id: 'chaos-orb', name: 'Chaos Orb', blurb: '+25% attack potency, destabilizing', rarity: 'rare', archetype: 'artifact', slot: 'hand', twoHanded: false, energyModifier: 30, set: 'singularity', effects: [effect('potency', { amount: 250 })] },
    riftheart: { id: 'riftheart', name: 'Riftheart', blurb: '+30% attack potency, destabilizing', rarity: 'rare', archetype: 'artifact', slot: 'hand', twoHanded: false, energyModifier: 40, set: 'riftheart', effects: [effect('potency', { amount: 300 })] },
    'sunforge-brand': { id: 'sunforge-brand', name: 'Sunforge Brand', blurb: '+15% crit damage', rarity: 'rare', archetype: 'magic', slot: 'hand', twoHanded: false, energyModifier: 0, set: 'singularity', effects: [effect('critDamage', { amount: 150 })] },
    "wayfinder's-edge": { id: "wayfinder's-edge", name: "Wayfinder's Edge", blurb: '+7.5% crit chance', rarity: 'rare', archetype: 'physical', slot: 'hand', twoHanded: false, energyModifier: 0, set: 'singularity', effects: [effect('critChance', { amount: 75 })] },
    'wispwind-cloak': { id: 'wispwind-cloak', name: 'Wispwind Cloak', blurb: '+5% dodge', rarity: 'rare', archetype: 'artifact', slot: 'body', twoHanded: false, energyModifier: 0, set: 'singularity', effects: [effect('dodge', { amount: 50 })] },
    'thunder-maul': { id: 'thunder-maul', name: 'Thunder Maul', blurb: '+5% stun chance', rarity: 'rare', archetype: 'physical', slot: 'hand', twoHanded: false, energyModifier: 0, set: 'singularity', effects: [effect('stunChance', { amount: 50 })] },
    'thornbed-buckler': { id: 'thornbed-buckler', name: 'Thornbed Buckler', blurb: '+5% counter chance', rarity: 'rare', archetype: 'physical', slot: 'hand', twoHanded: false, energyModifier: 0, set: 'singularity', effects: [effect('counterChance', { amount: 50 })] },
    'lunar-coin': { id: 'lunar-coin', name: 'Lunar Coin', blurb: '+10% luck', rarity: 'rare', archetype: 'artifact', slot: 'necklace', twoHanded: false, energyModifier: 0, set: 'singularity', effects: [effect('luck', { amount: 100 })] },
  };

  // ---- potions.rs ---------------------------------------------------------

  const allPotions = ['healing', 'purifying', 'potency'];
  const potionDefinitions = {
    healing: { id: 'healing', name: 'Healing Potion', blurb: 'restores 20 Health' },
    purifying: { id: 'purifying', name: 'Purifying Potion', blurb: 'cleanses corruption' },
    potency: { id: 'potency', name: 'Draught of Potency', blurb: '+20% attack potency, one battle' },
  };
  const startingKit = () => [
    { id: 'healing', uses: 1 },
    { id: 'purifying', uses: 1 },
  ];

  // ---- reward.rs: innates --------------------------------------------------

  const innates = {
    dawnmark: { name: 'Dawnmark', blurb: '+10% attack potency', potencyPermilles: balance.innatePotencyPermilles, stability: 0 },
    stillheart: { name: 'Stillheart', blurb: '+8 stability', potencyPermilles: 0, stability: balance.innateStability },
    emberstone: { name: 'Emberstone', blurb: '+5% attack potency, +4 stability', potencyPermilles: balance.innatePotencyPermilles / 2, stability: balance.innateStability / 2 },
  };
  const innateCatalog = [innates.dawnmark, innates.stillheart, innates.emberstone];

  // ---- wave.rs: the enemy table and the deterministic generation -----------

  const enemyNames = ['Husk', 'Wisp', 'Snake', 'Brute', 'Gargoyle', 'Reaver', 'Warden', 'Revenant'];

  const generateWave = (index) => {
    const wave = Math.max(index, 1);
    const count = Math.min(balance.waveBaseGroup + Math.trunc((wave - 1) / balance.waveGroupStep), balance.waveMaxGroup);
    const enemies = [];
    for (let slot = 0; slot < count; slot += 1) {
      enemies.push({
        name: enemyNames[((wave - 1 + slot) % enemyNames.length + enemyNames.length) % enemyNames.length],
        health: balance.waveBaseHealth + balance.waveHealthPerWave * (wave - 1),
        magicalShield: balance.waveBaseShield + Math.trunc((wave - 1) / balance.waveShieldEvery),
        physicalShield: balance.waveBaseShield + Math.trunc((wave - 1) / balance.waveShieldEvery),
        attacks: [{ damageType: 'physical', potency: balance.waveBasePotency + Math.trunc((wave - 1) / balance.wavePotencyEvery) }],
        essence: {
          solar: balance.waveBaseSolar + Math.trunc((wave - 1) / balance.waveSolarEvery),
          lunar: balance.waveBaseLunar + Math.trunc((wave - 1) / balance.waveLunarEvery),
        },
        innatePoison: null,
        resistances: null, // null = neutral profile
      });
    }
    return { enemies };
  };

  // ---- items.rs folds ------------------------------------------------------

  const isTriggered = (kind) => kind === 'applyPoison' || kind === 'rebuildShield';

  const grantedAttacks = (defs) => defs
    .flatMap((def) => def.effects)
    .filter((e) => e.kind === 'grantAttack')
    .map((e) => ({ damageType: e.damageType, potency: e.potency }));

  const potencyBonus = (defs) => Math.min(
    defs.flatMap((def) => def.effects)
      .filter((e) => e.kind === 'potency')
      .reduce((sum, e) => sum + e.amount, 0),
    balance.maxItemPotencyPermilles,
  );

  const neutralResistances = () => ({
    lunar: { kind: 'resistant', amount: balance.defaultResistance },
    physical: { kind: 'resistant', amount: balance.defaultResistance },
    poison: { kind: 'resistant', amount: balance.defaultResistance },
    solar: { kind: 'resistant', amount: balance.defaultResistance },
  });

  // Adds flat resistance to one type's response; immunity is left alone.
  const addResistance = (resistances, damageType, amount) => {
    const response = resistances[damageType];
    if (response.kind === 'immune') return;
    resistances[damageType] = { kind: 'resistant', amount: response.amount + amount };
  };

  const applyResistance = (defs, resistances) => {
    for (const def of defs) {
      for (const e of def.effects) {
        if (e.kind === 'resist') addResistance(resistances, e.damageType, e.amount);
      }
    }
  };

  const defaultChances = () => ({ counterChance: 0, critChance: 0, critDamage: 0, dodge: 0, luck: 0, stunChance: 0 });

  const applyChances = (defs, chances) => {
    for (const def of defs) {
      for (const e of def.effects) {
        if (e.kind === 'counterChance') chances.counterChance += e.amount;
        else if (e.kind === 'critChance') chances.critChance += e.amount;
        else if (e.kind === 'critDamage') chances.critDamage += e.amount;
        else if (e.kind === 'dodge') chances.dodge += e.amount;
        else if (e.kind === 'luck') chances.luck += e.amount;
        else if (e.kind === 'stunChance') chances.stunChance += e.amount;
      }
    }
    chances.critDamage = Math.min(chances.critDamage, balance.maxCritDamagePermilles);
  };

  const chancesOf = (defs) => {
    const profile = defaultChances();
    applyChances(defs, profile);
    return profile;
  };

  const carryingPurify = (defs) => defs.some((def) => def.effects.some((e) => e.kind === 'purify'));

  // ---- catalog.rs folds: set bonuses ---------------------------------------

  const setBonuses = (defs) => {
    const active = [];
    for (const id of allSets) {
      const set = sets[id];
      if (!set.bonus) continue;
      const equipped = defs.filter((def) => def.set === id && def.slot !== null).length;
      if (equipped >= set.threshold) active.push({ set: id, name: set.name, bonus: set.bonus });
    }
    return active;
  };

  const setPotencyBonus = (defs) => setBonuses(defs)
    .filter((active) => active.bonus.kind === 'potency')
    .reduce((sum, active) => sum + active.bonus.amount, 0);

  const setStabilityBonus = (defs) => setBonuses(defs)
    .filter((active) => active.bonus.kind === 'stability')
    .reduce((sum, active) => sum + active.bonus.amount, 0);

  const applySetResistance = (defs, resistances) => {
    for (const active of setBonuses(defs)) {
      if (active.bonus.kind === 'resistance') addResistance(resistances, active.bonus.damageType, active.bonus.amount);
    }
  };

  // ---- itemization.rs folds ------------------------------------------------

  const stabilityEffects = (defs) => defs
    .flatMap((def) => def.effects)
    .filter((e) => e.kind === 'stability')
    .reduce((sum, e) => sum + e.amount, 0);

  const netStabilityModifier = (defs) => defs
    .reduce((sum, def) => sum + archetypeStability(def.archetype), 0)
    + stabilityEffects(defs)
    + setStabilityBonus(defs);

  const totalWeight = (defs) => defs
    .reduce((sum, def) => sum + archetypeWeight(def.archetype), 0);

  const packStability = (defs) => stabilityEffects(defs);

  const effectiveStabilityWithInnates = (baseStability, equipped, pack, innateList) =>
    Math.max(
      baseStability + netStabilityModifier(equipped) + packStability(pack)
        + innateList.reduce((sum, innate) => sum + innate.stability, 0),
      balance.minEffectiveStability,
    );

  // The number of slot positions a slot occupies (two-handed counts two).
  const slotPositions = (defs, slot) => defs
    .filter((def) => def.slot === slot)
    .reduce((sum, def) => sum + (def.twoHanded ? 2 : 1), 0);

  // The single source of truth for equip eligibility; returns a rejection
  // reason string code or null when it fits:
  // { code: 'noSlot' | 'slotFull' | 'overweight', slot? }.
  const equipRejection = (defs, candidate, baseStability) => {
    if (candidate.slot === null) return { code: 'noSlot' };
    const needed = candidate.twoHanded ? 2 : 1;
    if (slotPositions(defs, candidate.slot) + needed > slotCapacity(candidate.slot)) {
      return { code: 'slotFull', slot: candidate.slot };
    }
    const carried = totalWeight(defs) + archetypeWeight(candidate.archetype);
    if (carried > weightCapacity(baseStability)) return { code: 'overweight' };
    return null;
  };

  const canPack = (pack) => pack.length < packCapacity();

  const affinityBonus = (defs) => {
    const physical = defs.some((def) => def.archetype === 'physical');
    const magic = defs.some((def) => def.archetype === 'magic');
    return physical && magic
      ? { name: 'Balanced Alignment', potencyPermilles: balance.balancedAlignmentPermilles }
      : null;
  };

  // The effective energy modifier after condition scaling.
  const effectiveModifier = (def, condition) => Math.trunc(def.energyModifier * condition / 100);

  // ---- reward.rs: the seeded offer stream -----------------------------------

  const isMilestone = (waveIndex) => waveIndex > 0 && waveIndex % balance.rewardMilestoneEvery === 0;
  const offersInnate = (waveIndex) =>
    isMilestone(waveIndex)
    && Math.trunc(waveIndex / balance.rewardMilestoneEvery) % balance.rewardInnateEvery === 0;

  const itemOffer = (id) => {
    const def = catalog[id];
    return {
      name: def.name,
      blurb: def.blurb,
      rarity: def.rarity,
      reward: { kind: 'item', item: { id, condition: 100 } },
    };
  };

  // Catalog order keeps the draw stable (reward.rs base_entries).
  const basePoolOrder = [
    'iron-sword', 'arcane-focus', 'rift-edge', 'lunar-signet', 'venom-vial',
    'abyssal-charm', 'petrified-plate', 'granite-signet', 'plaguecharm',
    'cinderfall-edge', 'cindertouch-charm', 'moonveil-plate', 'veiled-signet',
    'nightsky-helm', 'moonmist-charm', 'stillwater-signet', 'calmstone-boots',
    'still-charm', 'adderfocus', 'cinderward-signet', 'emberward-charm',
    'wardstone', 'lodestone', 'tidebound-ring', 'stonebound-charm', 'blight-ring',
    'era-6-elixir', 'deep-sea-charm', 'riftwrath-focus', 'emberlash-focus',
    'emberwrath-sigil', 'ashen-signet', 'umbral-wardstone', 'vigil-plate',
    'purifying-locket', 'regal-venom', 'venomsoak-band', 'toadstone-sigil',
    'emberguard-plate', 'aegis-of-embers',
  ];
  const uncommonItems = new Set(basePoolOrder.slice(21));

  const offerPool = (milestone, luckPermille) => {
    const entries = basePoolOrder.map((id) => ({
      choice: itemOffer(id),
      weight: uncommonItems.has(id) ? balance.offerWeightUncommon : balance.offerWeightCommon,
    }));
    for (const potionId of allPotions) {
      const def = potionDefinitions[potionId];
      entries.push({
        choice: { name: def.name, blurb: def.blurb, rarity: 'common', reward: { kind: 'potion', potion: potionId } },
        weight: balance.offerWeightCommon,
      });
    }
    if (milestone) {
      // Luck adds to the Rare tier's weight, uncapped.
      const rareWeight = balance.offerWeightRare + Math.trunc(luckPermille / balance.luckWeightDivisor);
      for (const id of ['chaos-orb', 'riftheart', 'sunforge-brand', "wayfinder's-edge",
        'wispwind-cloak', 'thunder-maul', 'thornbed-buckler', 'lunar-coin']) {
        entries.push({ choice: itemOffer(id), weight: rareWeight });
      }
    }
    return entries;
  };

  // Draws `count` distinct choices from `pool`, each entry drawing with its
  // weight; the pool is expanded by weight so the draw is a plain uniform
  // pick (reward.rs draw_items). Distinctness is within the offer only.
  const drawItems = (rng, pool, count) => {
    const expanded = [];
    pool.forEach((entry, index) => {
      for (let repeat = 0; repeat < entry.weight; repeat += 1) expanded.push(index);
    });
    const choices = [];
    while (choices.length < count) {
      const candidate = expanded[rng.below(expanded.length)];
      if (candidate === undefined) break;
      const choice = pool[candidate].choice;
      if (!choices.some((seen) => seen.name === choice.name)) choices.push(choice);
    }
    return choices;
  };

  // Generates the reward choices presented after a victory at `waveIndex`:
  // the seeded 1-of-3 with the run's total luck folded into the milestone
  // Rare weight. Unlocked relics stay out of the prototype (meta out of
  // scope), so the relic pool contribution is empty.
  const offerRewards = (runSeed, waveIndex, luckPermille) => {
    const rng = window.GAME.rng.createRng(window.GAME.rng.offerSeed(runSeed, waveIndex));
    const choices = [];
    if (offersInnate(waveIndex)) {
      const innate = innateCatalog[rng.below(innateCatalog.length)];
      choices.push({ name: innate.name, blurb: innate.blurb, rarity: null, reward: { kind: 'innate', innate } });
    }
    const pool = offerPool(isMilestone(waveIndex), luckPermille);
    for (const choice of drawItems(rng, pool, balance.rewardOfferCount - choices.length)) {
      choices.push(choice);
    }
    // Rotating keeps the auto-pick from always landing on the same slot.
    const offset = rng.below(choices.length);
    return choices.slice(offset).concat(choices.slice(0, offset));
  };

  // ---- rules.rs: essence scaling (pure parts) -------------------------------

  const scaledGain = (base, modifier) => (base <= 0 ? 0 : Math.trunc(base * (100 + modifier) / 100));

  window.GAME.data = {
    addResistance,
    affinityBonus,
    applyChances,
    applyResistance,
    applySetResistance,
    archetypeWeight,
    balance,
    canPack,
    catalog,
    chancesOf,
    carryingPurify,
    effectiveModifier,
    effectiveStabilityWithInnates,
    equipRejection,
    generateWave,
    grantedAttacks,
    isTriggered,
    neutralResistances,
    offerRewards,
    packCapacity,
    potionDefinitions,
    potencyBonus,
    scaledGain,
    setPotencyBonus,
    sets,
    slotCapacity,
    slotPositions,
    startingKit,
    totalWeight,
    weightCapacity,
  };
})();