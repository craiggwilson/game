// Engine lane: splitmix64 PRNG, a faithful port of crates/game/src/rng.rs.
//
// 64-bit wrap is done in BigInt (never float64): the stream must match the
// Rust goldens bit for bit. Seeds cross the boundary as Number or BigInt;
// internal state is always BigInt.
window.GAME = window.GAME || {};
(function () {
  'use strict';

  const GOLDEN = 0x9e3779b97f4a7c15n;
  const MIX_C1 = 0xbf58476d1ce4e5b9n;
  const MIX_C2 = 0x94d049bb133111ebn;

  // The splitmix64 finalizer: avalanches every input bit into every output
  // bit, so nearby seeds draw from unrelated parts of the stream.
  const mix64 = (value) => {
    let v = BigInt.asUintN(64, BigInt(value));
    v = BigInt.asUintN(64, (v ^ (v >> 30n)) * MIX_C1);
    v = BigInt.asUintN(64, (v ^ (v >> 27n)) * MIX_C2);
    return BigInt.asUintN(64, v ^ (v >> 31n));
  };

  // A tiny deterministic PRNG (a splitmix64 stream). A zero seed is kicked
  // off with the golden-ratio constant so the stream never stalls at zero.
  const createRng = (seed) => {
    let state = BigInt.asUintN(64, BigInt(seed));
    if (state === 0n) state = GOLDEN;
    const nextU64 = () => {
      state = BigInt.asUintN(64, state + GOLDEN);
      return mix64(state);
    };
    // A value in 0..bound, or zero for a zero bound.
    const below = (bound) => {
      if (bound <= 0) return 0;
      return Number(nextU64() % BigInt(bound));
    };
    // Rolls against a per-mille chance: true when the draw lands under it.
    // The draw is consumed whatever the chance — a zero chance never fires
    // but still advances the stream.
    const roll = (permille) => permille > below(1000);
    return { nextU64, below, roll };
  };

  // The deterministic per-battle seed: the run seed mixed with the wave
  // index (rng.rs::battle_seed). A wave index below one clamps to one.
  const battleSeed = (runSeed, waveIndex) => {
    const wave = waveIndex > 0 ? BigInt(waveIndex) : 1n;
    const mixed = BigInt.asUintN(64, wave * GOLDEN);
    return mix64(BigInt.asUintN(64, BigInt(runSeed) ^ mixed));
  };

  // The offer stream's per-wave seed (reward.rs::offer_seed, private there):
  // the same mix shape as battle_seed.
  const offerSeed = (runSeed, waveIndex) => {
    const wave = waveIndex > 0 ? BigInt(waveIndex) : 1n;
    const mixed = BigInt.asUintN(64, wave * GOLDEN);
    return mix64(BigInt.asUintN(64, BigInt(runSeed) ^ mixed));
  };

  window.GAME.rng = { battleSeed, createRng, mix64, offerSeed };
})();