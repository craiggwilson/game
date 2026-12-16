# prototype-html — engine ↔ UI contract

The HTML prototype is a **presentation-layer sibling** of the Bevy prototype
(`prototype/`): same run loop, same rules. The contract below is
**engine-agnostic**: two implementations exist — the WASM bridge over the
real Rust core (`src/engine-wasm.js` + `crates/game-wasm`, the primary) and
the JavaScript rules port (`src/engine.*.js`, the fallback) — plus the
scripted mock (`src/mock.js`). The UI boots whichever is available (see
`pickCreateGame` in `src/ui.js`) and is identical on either.

## Scope

In scope (mirrors the Bevy prototype exactly):

- Run loop: **manage → battle → reward → next wave**; death → run-end summary;
  retreat → wave repeats (once per run).
- Combat: seeded round machine with per-exchange stepping, volley/counter,
  dodge/crit/stun/counter chances, poison, shields, resistances, essence,
  lifecycle states (unique/transformed/corrupted), auto-drink policy,
  pause-and-queue potions, target designation, pack-item firing.
- Inventory: equipment doll (helmet, body, boots, hand ×2, ring ×2,
  necklace), 4-position pack, 3-position potion belt, weight limits,
  affinities, set bonuses, innates.
- Rewards: seeded 1-of-3 offers with rarity tiers and milestone pools.
- Waves: deterministic `generate_wave` from the wave index.
- Autobattle setting: on = automatic rounds + pause-and-queue; off = stepped
  rounds with designation/drinking/firing.

Out of scope (note in README, do not build): sanctum/meta progression,
shards, save files, audio, keyboard input, WASM.

**Mouse-only is a hard requirement**: zero `keydown`/`keyup` handlers anywhere;
every control reachable by click/touch/drag/hover.

## Directory layout and file ownership

```
prototype-html/
  index.html             [UI lane]   the page; loads everything, boots the game
  src/style.css          [UI lane]
  src/ui.js              [UI lane]   (may add src/ui-*.js; index.html references them)
  src/mock.js            [UI lane]   mock engine with the SAME API, scripted data
  src/engine.rng.js      [engine lane]  window.GAME.rng
  src/engine.data.js     [engine lane]  window.GAME.data
  src/engine.combat.js   [engine lane]  window.GAME.combat
  src/engine.game.js     [engine lane]  window.GAME.engine
  test/engine.test.html  [engine lane]  headless assertion page
  assets/sprites/*.png   [done] 16 sprites copied from prototype/assets/sprites
  CONTRACT.md            [orchestrator] this file
```

Neither lane edits a file outside its ownership. Neither lane runs `jj` or
`git` commands (the orchestrator commits). No build step, no dependencies,
no ES modules — the app must work opened directly via `file://`:

- Classic `<script src=...>` tags only (no `type="module"`, no `import`).
- ES2022 is fine (optional chaining, `??`, class fields, BigInt).
- Each file is an IIFE assigning onto the `window.GAME` namespace:
  `window.GAME = window.GAME || {}`.
- `'use strict'` per file. No `eval`, no innerHTML with untrusted data
  (all data is static, but prefer `textContent`).

## Boot wiring

`index.html` loads, in order: `src/engine.rng.js`, `src/engine.data.js`,
`src/engine.combat.js`, `src/engine.game.js`, `src/style.css`, `src/ui.js`
(the UI lane also adds any `src/ui-*.js` and `src/mock.js` as needed).

`ui.js` picks the engine at boot:

```js
const createGame = (window.GAME && window.GAME.engine && window.GAME.engine.createGame)
  || (window.GAME && window.GAME.mock && window.GAME.mock.createGame);
```

So the UI must run standalone against the mock, and run identically against
the real engine with **no UI changes**. The engine lane must guarantee that
after its four files load, `window.GAME.engine.createGame` exists.

## Engine API (`window.GAME.engine`)

```js
const game = Engine.createGame({ seed: 85 });   // default seed 85 (0x55)
```

- `game.getState()` → snapshot (below). Fresh object each call; never mutate
  what the UI holds — hand out copies or new objects.
- `game.subscribe(fn)` → unsubscribe function. `fn(snapshot)` fires after
  every mutation (any action, any phase change).
- `game.step()` → drives the battle step machine **one exchange** (the Rust
  `Battle::step`): returns `{kind:'exchange', event}` or
  `{kind:'roundComplete', outcome}` where outcome is
  `'victory'|'defeat'|'stalemate'|'ongoing'`. The UI owns pacing; the engine
  never timers. Between rounds (outcome `ongoing` and machine idle) agency
  actions are legal; mid-round agency actions return `{ok:false, message}`.

### Actions

Every action returns `{ok: boolean, message: string}` (message = banner line:
rejection reason, log line) and fires subscribers on success.

Manage phase:
- `equipFromPack(packIndex)` — core `itemization::equip_from_pack` rules
  (slot capacity, two-handed, weight); on rejection the item may route to the
  pack per the Bevy `apply_choice` rules.
- `unequipToPack(loadoutIndex)`
- `swap(from, to)` — `from`/`to` are `{zone: 'pack' | 'loadout', index}`;
  swaps the two items' positions when the rules allow it (the incoming item
  fits the target slot type + capacity, two-handed rules hold, weight stays
  within capacity); rejects with the failed constraint otherwise. Manage
  phase only. The drag-and-drop "flip-flop" seam.
- `discard(zone, index)` — `zone` is `'pack'` or `'loadout'`; **manage and
  reward** phases (the player must be able to make room while a reward is
  on screen). Destroys the item outright (frees its slot position and
  weight) — the make-room counterpart to a blocked reward choice. Returns
  `{ok, message}` naming what was discarded.
- `drinkPotion(beltIndex)` — between waves (heal capped at max, purify
  refused-without-spending when clean, potency refused while readied)
- `toggleAutobattle()`
- `startBattle()` — manage → battle; builds the battle seeded exactly as the
  Bevy prototype wires seeds (see `prototype/src/playback.rs` / `run.rs`).

Battle phase (agency between rounds; gated by the autobattle setting as in
the Bevy prototype):
- `designate(enemyId)` — stable enemy id from the snapshot; cleared when the
  designated enemy falls
- `drink(beltIndex)` — agency-off immediate between-round drink
- `queuePotion(beltIndex)` — autobattle-on pause-and-queue; single slot
- `firePackItem(packIndex)` — agency-off carried trigger reserve
- `retreat()` — once per run (`retreatSpent` on the run); wave repeats

Reward phase:
- `chooseReward(offerIndex)` — applies the choice, then advances to the next
  wave's manage phase. **Item offers that fit nowhere (no slot position and
  no pack room) are REFUSED** with a message directing the player to skip or
  trash something first — the silent "left behind" is gone. (Frontend policy:
  the Bevy prototype keeps its own left-behind routing; the core is
  untouched.) Potions belt (a full belt still leaves the potion behind, per
  the belt rule). Defeat instead moves to run-end.
- `skipReward()` — forgo the offer without taking anything; the wave still
  advances. The pressure valve when the inventory is full.

Any phase:
- `newRun(seed?)` — fresh run (default keeps the current seed).

### Snapshot shape (all camelCase; this is the exact UI-facing shape)

```js
{
  phase: 'manage' | 'battle' | 'reward' | 'runEnd',
  wave: 1,                  // 1-based; the wave being fought / about to fight
  seed: 85,
  autobattle: true,
  health: 60, maxHealth: 60,
  solar: 0, lunar: 0,       // accrued essence; signature = solar + lunar
  stability: 60,             // base stability
  effectiveStability: 60,    // after loadout, pack aura, innates
  chances: { crit, critDamage, dodge, stun, counter, luck },
                             // run-level per-mille fold (loadout + pack auras)
                             // — exactly what the combatant enters the fight
                             // with; the doll stats show it between waves
  wavePreview: null | [FoePreview],
                             // the formation fought NEXT: manage →
                             // generateWave(run.wave); reward →
                             // generateWave(run.wave + 1) (the counter has
                             // not advanced yet there); null in battle/runEnd
  wavePreviewFor: null | number, // the wave number wavePreview describes
  // Sets with at least one EQUIPPED member (pack items never count toward
  // completion — the core's semantics): progress + the bonus they grant.
  sets: [SetProgress],
  // The Balanced Alignment affinity fold over the loadout, or null.
  affinity: { name, potencyPermilles } | null,
  // The last COMPLETED fight (victory, defeat, or retreat): the manage-phase
  // briefing's "last battle" block. Damage = direct-strike health damage
  // (poison ticks excluded); essence = what the fight granted.
  battleSummary: null | {
    wave, rounds, damageDealt, damageTaken, kills,
    essenceSolar, essenceLunar,
  },
  // Cumulative over the run: the briefing's "session so far" block.
  sessionTotals: {
    battlesWon, retreats, rewardsTaken, rewardsSkipped,
    damageDealt, damageTaken, kills,
  },
  state: { kind: 'blank' }
       | { kind: 'unique', ability: '...' }
       | { kind: 'transformed', type: 'solar'|'lunar', ticks: n }
       | { kind: 'corrupted', ticks: n },
  potencyBuff: 0,
  retreatSpent: false,
  weight: { carried: 0, capacity: 10 },
  strikePreview: 10,          // run.rs strike_preview
  loadout: [Item],            // equipped items
  pack: [Item],                // carried items (aura)
  belt: [Potion],              // potions
  innates: [Innate],
  acquired: ['...'],           // names of everything taken, in order
  offers: null | [Offer],      // reward phase only
  messages: ['...'],           // transient banner lines (latest last; UI may trim)
  log: [LogRound],             // battle trace, one entry per resolved round
  battle: null | BattleState,
}
```

```js
Item = {
  id: 'iron-sword',            // stable catalog id
  name: 'Iron Sword',          // resolved from the catalog at snapshot time
  blurb: '...',
  archetype: 'physical' | 'magic' | 'artifact',
  rarity: 'common' | 'uncommon' | 'rare', // the catalog tier (same palette as
                                          // the reward cards: gray/blue/gold)
  slot: 'helmet'|'body'|'boots'|'hand'|'ring'|'necklace' | null,
  twoHanded: false,
  condition: 100,
  weight: 2,                    // balance::archetype_weight(archetype)
  energyModifier: 0,
  set: { id, name, threshold, bonusName, bonusBlurb } | null,
  effects: [Effect],
}
Effect = { kind: 'applyPoison', damagePerTick, rounds }
       | { kind: 'grantAttack', damageType, potency }
       | { kind: 'critChance', amount } | { kind: 'critDamage', amount }
       | { kind: 'dodge', amount } | { kind: 'counterChance', amount }
       | { kind: 'luck', amount } | { kind: 'potency', amount }
       | { kind: 'purify' } | { kind: 'rebuildShield', ... }
       | { kind: 'resist', damageType, amount } | { kind: 'stability', amount }
       // — port EVERY EffectKind variant 1:1 from items.rs; the list above is
       // illustrative. Condition-gated effects carry {when: Condition|null}.

Potion = { id: 'healing'|'purifying'|'potency', name, blurb }
Innate = { name, blurb, potencyPermilles, stability }
Offer  = { name, blurb, rarity: 'common'|'uncommon'|'rare'|null /* null = innate */,
           reward: { kind: 'item'|'innate'|'potion', ... } }
LogRound = {                       // port of RoundLog, camelCase
  round: 1,
  strikes: [Strike], dodges: [Dodge], stuns: [Stun],
  itemTriggers: [ItemTrigger], autoDrinks: [AutoDrink], queuedDrinks: [QueuedDrink],
  enemiesRemaining: 2, playerHealth: 58, playerMagicalShield: 6,
  playerPhysicalShield: 6, signature: 0, state: {...},
}
FoePreview = {                     // wavePreview rows (wave.rs generate_wave)
  name, health, magicalShield, physicalShield,
  attacks: [{ damageType, potency }],
  essence: { solar, lunar },
  innatePoison: null | { damagePerTick, rounds },
  resistances: null | {...},       // null = neutral profile
}
SetProgress = {                    // one row per set with an equipped member
  id, name,
  equipped: 2,                      // equipped members (NOT pack)
  total: 4,                         // catalog items in the set
  threshold: 3,                     // equipped count that activates the bonus
  active: false,                    // equipped >= threshold — nuance:
                                    // single-item sets never fire the core's
                                    // fold; both engines compute the row
                                    // identically (documented in code)
  bonusName, bonusBlurb,            // the set's bonus (same strings as Item.set)
}
Strike = { crit, damage: {health, shield, power}, damageType: 'physical'|'solar'|'lunar'|'poison',
           source, target }        // source/target: 'player' or the enemy name
Dodge = { attacker, victim }
Stun = { target }
ItemTrigger = { kind: Effect, restored, target }
AutoDrink = { restored }
QueuedDrink = { potion, restored }
```

```js
BattleState = {
  round: 0,
  over: null | { result: 'victory'|'defeat'|'retreated'|'stalemate' },
  designated: null | enemyId,
  queuedPotion: null | beltIndex,
  stepping: false,                 // true between exchanges inside a round
  player: Combatant,
  enemies: [Enemy],
}
Combatant = {
  name: 'player',
  health: { current, max },
  magicalShield: { current, max },
  physicalShield: { current, max },
  poison: null | { damagePerTick, rounds },
  stunned: false,
  chances: { crit, critDamage, dodge, stun, counter, luck },   // per-mille
  resistances: { physical: Resp, solar: Resp, lunar: Resp, poison: Resp },
  attacks: [{ damageType, potency }],
}
Resp = { kind: 'resistant', amount } | { kind: 'immune' }   // DEFAULT_RESISTANCE
Enemy = Combatant & { id: 3, essence: { solar, lunar }, innatePoison: null | Poison }
```

## Rules source map (engine lane reads these)

| Concern | Rust source |
| --- | --- |
| splitmix64 RNG, per-mille rolls | `crates/game/src/rng.rs` |
| Balance constants, caps, ENEMY_CHANCES | `crates/game/src/balance.rs` |
| Item model, EffectKind, Chances fold, potency | `crates/game/src/items.rs` |
| Catalog: 42 items, sets, names/blurbs | `crates/game/src/catalog.rs` |
| Slots, weights, equip/unequip/pack, affinity, effective stability | `crates/game/src/itemization.rs` |
| Wave generation + enemy stat table | `crates/game/src/wave.rs` |
| Potions, belt, starting kit | `crates/game/src/potions.rs` |
| Stats, purify, degrade, uniqueness/corruption, apply_reward | `crates/game/src/rules.rs` |
| effective_power fold | `crates/game/src/combat.rs` |
| Reward offers, tiers, milestones, innates, luck | `crates/game/src/reward.rs` |
| **The round/step machine** (new, new_with_seed, step, drink, queue_potion, use_pack_item, designate, retreat, tick_state, collect_the_fallen) | `crates/game/src/battle.rs` |
| Frontend run glue: phases, START_* constants, RUN_SEED, apply_choice, carry_back, use_potion, offers_for, strike_preview, player_combatant | `prototype/src/run.rs` |
| Phase/pacing glue, seed wiring, autobattle loop | `prototype/src/playback.rs` |
| Arc picker policy (fidelity gate) | `crates/game/examples/gameplay.rs` (`--fast`) |
| Rule intent tie-breakers | `openspec/specs/*/spec.md` |

The engine lane ports **both** the core rules and the frontend run glue
(run.rs/playback.rs responsibilities) into `window.GAME.engine`. The mock and
the real engine must be swappable without UI changes.

## Fidelity gates (engine lane, verified in `test/engine.test.html`)

1. **splitmix64 goldens**: extract the first 8 outputs for seeds 0 and 85
   from the Rust (`nix develop -c` + a scratch test or `cargo test -p game rng
   -- --nocapture`; do NOT commit Rust changes) and pin them in JS. Use BigInt
   or hi/lo 32-bit pairs — never float64 for 64-bit wrap.
2. **Wave generation**: waves 1–20 match `wave.rs` (names, health, shields,
   attacks, essence, resistances, innate poison). Extract from Rust if unsure.
3. **Offer stream**: `offer_rewards(85, wave, [], luck)` for waves 1–10 at
   luck 0 matches the Rust pool + weights exactly.
4. **Committed arc**: port the `--fast` picker policy from
   `crates/game/examples/gameplay.rs`; the JS replay on seed 85 must
   **clear 15 waves and fall at 16** (balance-tuning baseline). Run the Rust
   probe first to capture the reference: `nix develop -c cargo run -p game --
   example gameplay -- --fast`. If the policy proves impractical to port, the
   floor is ≥10 waves cleared with the actual number reported.
5. **Determinism**: same seed played twice → byte-identical traces.
6. **Damage spot-checks**: 3+ hand-computed cases through the full mitigation
   chain (resistance → shield split → health floor, crit cap, poison bypass).

The test page writes `PASS n/m` / `FAIL …` lines into `<pre id="results">`
and sets `document.title`. Headless run:

```
chromium --headless=new --no-sandbox --disable-gpu --disable-dev-shm-usage \
  --dump-dom file://$PWD/prototype-html/test/engine.test.html
```

## UI requirements (UI lane)

Layout mirrors the Bevy prototype's five-panel design (read
`prototype/src/scene.rs` for intent, `playback.rs` for pacing/phases — do not
copy pixel-for-pixel; this is a new presentation):

- **Top HUD**: wave number, health bar (attrition: current/max from the run),
  solar/lunar essence, stability (base + effective), weight carried/capacity,
  strike preview, lifecycle state badge, autobattle toggle, retreat status,
  new-run button (with optional seed field — mouse-operable).
- **Left: equipment doll** — slot-shaped drop zones around the player sprite
  (helmet, body, boots, hand ×2, ring ×2, necklace), live stat readout.
- **Right: pack (4 positions) + potion belt (3) + innates list**.
- **Center: canvas battle scene** — player left, enemy formation right
  (frontmost first), sprites from `assets/sprites/` scaled with
  `imageSmoothingEnabled = false` (crisp pixels).
- **Bottom: battle log** (toggleable), mirroring `log`/events round by
  round; plus the banner/message area for action rejections.

Battle scene animation checklist (this is the "really good graphics" ask —
invest here):

- Idle bob (per-combatant phase offset), ground shadows.
- Attack lunge toward the target; hit flash (tint/white overlay); knockback
  nudge; screen shake scaled by damage, bigger on crits.
- Floating damage numbers colored by damage type (physical, solar, lunar,
  poison); `DODGE`/`MISS` text on dodges; crit treatment (bigger, starry,
  distinct color); stun icon over stunned combatants; poison bubble ticks.
- Shield shimmer arcs when shields absorb; essence orbs flying to the HUD on
  kills; death dissolve (particles + fade); wave-start banner sweep.
- Ambient background: layered gradients + slow drifting particles/mist on the
  canvas; vignette. Pixel-art crisp UI (`image-rendering: pixelated`).
- Pacing constants from playback.rs: strike pause 300 ms, round pause 700 ms;
  mouse-only speed controls (pause / 1× / 2× / 4×) while autobattling.

Interaction:

- **Drag & drop** (Pointer Events: `pointerdown/move/up` +
  `setPointerCapture`): pack ↔ doll slots, doll → pack. Drag ghost follows
  the cursor; valid drop zones highlight; invalid drops shake and show the
  engine's rejection `message` in the banner. Click-select → click-target
  works as a fallback (and for touch). Belt potions: click to use/drink.
- **Designate**: click an enemy in the scene (agency-off); designated enemy
  gets a reticle/marker.
- **Reward phase**: three cards dealing in, rarity-colored borders
  (common/uncommon/rare/innate), hover lift + glow, blurb + effects preview,
  click to choose.
- **Tooltips** on every item/potion/innate (name, blurb, slot, archetype,
  weight, condition, set, effects, chances).
- Phase transitions crossfade/slide; manage-phase controls (start battle,
  toggle autobattle, drink, equip) are all buttons/drag targets.
- `src/mock.js`: a scripted engine with the same API (3-wave loop: strike
  exchanges including crit/dodge/stun/counter/poison/death, a reward, and a
  defeat ending) so the UI is fully buildable and demoable standalone.

## Style

Dark-fantasy palette keyed to the sprite palette (player greens, enemy reds,
magic purples, artifact golds — see `prototype/assets/README.md`). UI chrome
in DOM/CSS; the battle scene in canvas. No external fonts/CDNs (must work
offline from `file://`).