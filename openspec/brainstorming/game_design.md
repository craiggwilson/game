# Game Concept: Roguelite/Roguelike Auto-Battler

## Core Loop
- Start with nothing.
- Defeat enemies in combat.
- Choose a reward (loot) for winning a battle.
- Advance to the next encounter.

## Combat & Gameplay
- **Auto-Battler Mechanics**: Combat is likely automated or semi-automated, focusing on preparation and build synergy rather than twitch reflexes.
- **Progression**: Increasing difficulty, loot-driven power spikes.

## Inventory & Itemization
- **Loot Acquisition**: Central to the game loop.
- **Inventory Management**:
    - **Equippable Slots**: Body-part slots — helmet, body, boots, hand
      (interchangeable — "left or right doesn't matter", holds two), ring ×2,
      necklace (Craig, 2026-12-07, revised the same day). Two-handed items
      occupy both hand slots — one big weapon or two one-handed, the user's
      choice. Implemented by `equippable-slots`.
    - **Weight Limits**: Physical constraints on how much loot a player can carry.
    - **Backpack**: Carries a number of things — an expandable magic backpack
      could carry more (Craig, 2026-12-07). Holds spare equipment, and items
      never equipped in a slot but carried for their benefit: magical items
      that imbue a passive aura just by being in the pack. Implemented by
      `backpack`: a count-capped pack (four positions) whose carried items
      fold their explicit effects as an aura. Swapping between pack and
      loadout (`unequip_to_pack` / `equip_from_pack`) is implemented by
      `inventory-swap`, with the prototype's manage phase offering it out of
      combat. Potions no longer ride the pack: `active-potion-use` shipped
      them on their own dedicated belt (see below).
    - **Set Bonuses**: Synergy between multiple items of the same set.
      Implemented by `item-sets`: items belong to named sets, and equipping a
      set's threshold grants its bonus (Potency / Stability / Resistance
      shapes); the Balanced Alignment affinity coexists as an elemental
      pairing. The content phase's first batch (`catalog-expansion`) landed:
      a playstyle taxonomy, six new sets (Cinderfall Pact, Moonveil Wards,
      Stillwater Vigil, Venomsoak Regalia, Emberguard Aegis, and the
      single-item Riftheart), and 24 items — 42 in the offer pool. Later
      batches grow the catalog on this schema toward the hundreds.
- **Item Diversity**:
    - **Types**: Physical vs. Magic items.
    - **Attributes**: Damage, Defense, Resistance, and other combat-related stats.
    - **Synergies**: Wildly diverse items designed to support many different playing styles (builds).

## Narrative & Story
- Initially focused on gameplay mechanics.
- Story/lore to be developed once core systems are established.

## Technical Requirements
- **Language**: Rust
- **Engine**: To be decided.
- **Standards**: Follow the project's established coding standards (Nix, Rust lints, etc.).

## Implementation Roadmap

### Phase 1: Engine & Core Setup (Current)
- [x] Engine Selection: Bevy (0.20.1)
- [x] Project Scaffolding: Workspace structure, Nix dev shell with Bevy dependencies.
- [x] Linting/Formatting: Clippy and rustfmt configured and passing.

### Phase 2: Core Loop & Combat
- [x] Basic 2D rendering and input handling. (`visual-battle-prototype` archived — the Bevy prototype exists; the graphical issues Craig reported are resolved by the prototype rebuilds)
- [x] Auto-battler combat system (entities, health, damage). (round-based combat, damage types, shields — archived)
- [x] Human combat agency: steppable rounds, target designation, between-round potion use, pause-and-queue, retreating. (`combat-agency` + `retreat` changes; auto-throwing remains deferred)
- [x] Simple enemy spawning and wave progression. (`wave-progression` archived — deterministic `generate_wave` from the wave index, difficulty scaling, the committed arc)

### Phase 3: Inventory & Itemization
- [x] Inventory system (slots, weight limits). (weight limits + affinity + body-part slots + backpack + inventory swap shipped)
- [x] Item data model (physical/magic, attributes, synergies). (archetype, effects, potency, affinity)
- [x] Loot acquisition and reward selection. (`reward-choice` archived — seeded 1-of-3 offers, milestone tiers, innate abilities)

### Phase 4: Progression & Polish
- [x] Set bonuses and complex synergies. (Balanced Alignment affinity applied in combat)
- [x] Meta-progression — the sanctum loop. (`meta-progression` + `persistent-health` + `active-potion-use` archived — shards, save slot, unlocks, run attrition, the potion belt)
- [ ] Story/lore integration (optional).
- [ ] UI/UX polish and balance tuning. (The UI/UX half is partially shipped by
  `prototype-playable-ui` — pixel-art sprites, the equipment doll, drag & drop,
  the live stat panel, the log toggle; balance tuning remains deferred.)

> Status refreshed 2026-12-12 for `prototype-playable-ui` — the agency layer
> is complete, every named roadmap item through Phase 3 has shipped, and the
> prototype rebuild resolves the parked graphical issues Craig reported
> (Craig, 2026-12-11). This change also partially ships Phase 4's "UI/UX
> polish and balance tuning": the UI/UX half lands here (pixel-art sprites,
> the equipment-doll inventory with drag & drop, the always-live stat panel,
> the toggleable battle log); balance tuning remains deferred. Still deferred:
> combat RNG (Craig deferred), auto-throwing offensive consumables (no settled
> policy, no offensive consumables exist yet), and actively usable trigger
> items (trigger effects exist and ship — Venom Vial, Aegis of Embers, Era4Fang
> — but fire only automatically while equipped; manual activation, including
> from the pack, is deferred).

## Architecture: Core vs Presentation

To support multiple presentation layers (Text, TUI, Visual) without performance penalties, the project is split into two main layers:

### 1. `crates/game` (The Core)
- **Responsibility**: All game logic, state, and rules.
- **Dependencies**: `bevy` (with `default-features = false`). This gives us the ECS, math, and reflection but excludes rendering and windowing.
- **Isolation**: This crate knows nothing about pixels, screens, or keycodes. It only deals with data (Entities, Components) and logic (Systems).

### 2. `prototype` (The Presentation Layer)
- **Responsibility**: Visual rendering, input handling, and audio.
- **Dependencies**: `game` (the core) and `bevy` (full features).
- **Integration**: It adds the `GamePlugin` from the core crate and provides the visual "skin" (sprites, cameras, UI) for the ECS data.

### Benefits
- **Zero-Cost Abstraction**: Since both layers use the same ECS data structures, there is no "mapping" overhead between logic and presentation.
- **Flexibility**: We can easily add a `game-tui` crate later that uses the same `game` core but renders with `ratatui`.
- **Testability**: The core logic can be tested in isolation without needing a graphics context.

## Direction Updates

### 2026-12-07: Corruption is a live threat; RNG enters the design

- **Corruption must be a live threat in real runs** — something the player
  watches and balances, not a flavor state. Today it is unreachable at the
  frontends' base stability (Uniqueness fires before the corruption margin);
  making it live is a future change (lower stability, corruption-draining
  waves, or both — see `brainstorming/rewards.md` §4/§6).
- **RNG is coming to combat and rewards.** Planned chance mechanics: dodge,
  stun, counterattack, crit (chance + damage), and luck (better rewards), plus
  RNG for reward-offer generation itself. The core's current "no RNG" rule
  holds for now, but these will need a seeded RNG design that keeps runs
  reproducible. Rationale (Craig): a game wants genre commonality and variance
  — purely deterministic procedural play is not fun.
- **Reward inventory consolidated** in `brainstorming/rewards.md`: what exists
  (essence, five item effect kinds, affinity, state transitions), what is
  specced but not rewardable (purification), what is lore-only (Artifact
  Shards, further affinities), and what is new (crit/dodge/stun/counter/luck
  items). Open questions for review live in that file §6.

### 2026-12-08: Meta-progression — the sanctum loop

- **The between-run meta layer exists** (`meta-progression`, core `game::meta`):
  deep runs discover **Artifact Shards** — one per drop wave, first at wave 8
  then every 4, a pure function of the waves reached — and shards spend between
  runs on two unlock lanes: **era relics** (six, each a single-item set that
  joins the milestone offer pool at Rare weight once discovered) and **starting
  perks** (three, riding the existing innate machinery from wave one).
- **Death resets the character; the save slot survives** — shard balance plus
  the permanent unlocks. The text example owns the save file (`savegame.json`);
  the core stays serde-free plain data. The committed fresh-save arc is
  unchanged: an empty unlock set replays the same offers.
- **Characters are deferred**: the sanctum is where they will live later; this
  change lays the shard economy and the two unlock lanes they will spend from.

### 2026-12-08: Combat agency — autobattling as a setting, potions first

- **Autobattling becomes a config setting, not the only mode** (Craig). The game
  supports autobattling *and* human agency during combat — applying/throwing
  potions first, with choosing which enemy to attack and retreating as later
  expansions of the same agency layer.
- **Health persists across waves** (`persistent-health` change): the run becomes
  attrition — a fight's ending Health carries into the next, shields reset per
  battle, the sanctum fully heals. This re-tunes the archived balance pass and
  replaces its committed arc, and it is what makes between-wave healing mean
  something.
- **Active potion use** (`active-potion-use` change, builds on the above):
  consumable potions on a dedicated belt — healing, purifying, potency buff —
  usable between waves (the manage phase) and in combat. Autobattling keeps a
  defensive policy — auto-consume a healing potion when death is almost upon us.
  Potions come from a starting kit, the reward lane, and a sanctum shop.
  **Shipped**: a typed `PotionId` consumable (not an `Item` — no slot, no pack
  position, no aura fold) on a three-position belt; the starting kit is one
  healing and one purifying potion; the reward lane draws potions at Common
  weight (a full belt leaves the offer behind, mirroring the pack rule); the
  sanctum shop's repeatable lane buys potions into the carry; between waves,
  both frontends' manage steps drink heal / purify / ready the potency buff;
  and the auto-drink policy (below 300‰ Health, healing carried, autobattling
  on) fires before the enemy phase inside the deterministic round loop.
- **Deliberately noted, not yet built**: the human-agency layer remains
  deferred — auto-battling an *offensive* consumable throw has no obvious
  policy and will take extra effort; target selection and retreating join the
  agency layer later; actively throwing a carried potion in combat, and making
  carried trigger items (e.g. Plaguecharm) actively usable, belong to the same
  layer. The autobattle config flag shipped as the seam the layer hangs from.

### 2026-12-09: Combat agency — the first slice shipped

- **The agency layer's first slice is built** (`combat-agency` change, on the
  autobattle seam above): combat resolves as individually steppable rounds
  (`resolve_round`, with `resolve_battle` a loop wrapper over it — stepping a
  battle round by round produces the same trace as resolving it whole), the
  player may **designate the target of their volley between rounds** (a stable
  enemy id — the fallen-partition shifts positions — that persists until the
  designated enemy falls, redirecting the player's strikes only; triggered item
  effects keep their own targeting), and potions are usable **between rounds**
  (heal capped at max, purify, potency buff for the rest of the battle — the
  same potion rules the manage phase uses).
- **The autobattle setting is now flippable in both frontends** (default on, as
  shipped): the text example toggles it in its spend menu and steps interactive
  battles with a between-round prompt (`--fast` keeps the full-auto resolve so
  the committed arc stays byte-stable); the prototype toggles it in its manage
  phase and steps playback round by round with digits designating and `P`
  drinking. With the setting **on**, combat stays automatic and potions ride a
  **pause-and-queue** mechanic: pausing between rounds opens the belt, one
  queued potion consumes at the start of the character's next turn (just before
  the strike phase), the single slot refuses a second queue, and the auto-drink
  policy keeps running as the near-death backstop.
- **Still deferred, deliberately**: **retreating** (it needs a flee-semantics
  decision — keep the wave's attrition and forfeit the reward, end the run, or
  a cost — that this change does not make; the round-stepping seam is exactly
  what a later retreat would hang from) and **auto-throwing offensive
  consumables** (no settled policy; "use/toss" is read as consuming a belt
  potion). Making carried trigger items actively usable stays in the same
  deferred layer.

### 2026-12-09: Retreat — the agency layer is complete

- **Retreating shipped** (`retreat` change, hanging from the seam above): the
  deferred flee-semantics decision is made — retreating ends the **fight, and
  the wave repeats**. Between rounds, in **both** autobattle settings, the
  player may withdraw: attrition carries as-is (Health after the last resolved
  round), essence earned so far is kept, the wave's reward choice is forfeit,
  the wave counter does **not** advance, and the run re-fights the **same
  encounter** — generation is deterministic from the index, so the repeat is
  the same fight entered with the attrition it carried out. Craig (2026-12-09,
  revising the first grounding): retreat "shouldn't mean 'skip the wave.' The
  wave that was retreated from has to be repeated." The core gains
  `BattleResult::Retreated` and a pure seam — `Battle::retreat` drops the
  designation and queued potion, marks the battle ended, and leaves the trace
  ending mid-fight; `resolve_round`/`resolve_battle` never produce the retreat
  on their own.
- **Once per run is the bound** (Craig: "let's leave it as 1 per run for
  now"): the spent flag rides each frontend's `Run` (the core stays
  presentation-agnostic) and a second attempt is refused. Under the repeat
  semantics the bound also keeps the acknowledged **scouting loop** bounded —
  retreat to make the encounter visible, re-equip, and return is a real
  one-time lever, not a farm. The text example takes `r` at the between-round
  prompt in both settings; the prototype takes `R` during `StepWait`, its
  banner showing whether the retreat is spent. `--fast` never retreats, so the
  committed arc stays byte-stable. Judgment calls the decisions did not pin
  down — the manage phase after retreat, score semantics, keybinding placement,
  prompt wording — are recorded vetoable in the change's design addendum.
- **The agency layer is now complete**: **auto-throwing offensive
  consumables** (no settled policy) and making carried trigger items actively
  usable remain the deferred remainder.

### 2026-12-09: Active trigger use — carried triggers are spendable reserves

- **Active trigger use shipped** (`active-trigger-use` change, the agency
  layer's last named item): a carried (pack) trigger item's effect is no
  longer dormant. Between rounds, while the agency layer is active (the
  autobattle setting **off**, design decision 3), the player may fire one
  carried item's triggered effect: it applies **immediately** with the
  effect's own targeting — a poison application poisons the frontmost
  surviving enemy, a shield rebuild restores the player's targeted shield
  toward its maximum. Equipped items' triggered effects keep resolving
  automatically each round, unchanged. A trigger item carried in the pack is
  now a **tactical reserve**: spend the round's action to land poison or
  rebuild a shield at a moment of choosing, instead of committing an equip
  slot to an effect that auto-fires whenever its condition holds.
- **The bound is the round's action** (design decision 2): firing is just
  another option in the one-action-per-round between-round prompt, competing
  with designating and drinking — no new tracking. Firing never spends the
  item; the reserve survives to fire again. The core seam is
  `Battle::use_pack_item(index)` beside `drink`/`designate`/`retreat`, and
  the triggered-effect application is factored into a shared helper the
  round's item phase and the seam both use, so the two can never diverge.
  Resolution never fires a pack trigger on its own — active use is an
  external action like designation and drinking, so determinism is
  preserved.
- **The frontends**: the text example fires with `f` + a number at the
  between-round prompt (agency setting), the prompt listing the fireable
  carried items — items carry no name of their own, so the trigger effect is
  the item's identity. The prototype fires with `F` during `StepWait`
  (agency setting), `Tab` cycling the pack's fire selection, the banner
  showing the fireable carried items or that none are carried. `--fast`
  never fires, so the committed arc stays byte-stable. Judgment calls the
  decisions did not pin down — the effect's condition not gating active
  use, between-round application skipping the round log (matching `drink`,
  the frontends print the notice), and the keybinding wording — are
  recorded vetoable in the change's design addendum.
- **The deferred remainder shrinks**: **auto-throwing offensive
  consumables** (no settled policy) and **active use while autobattling**
  (firing through the pause — a vetoable follow-up if Craig wants reserves
  spendable in the hands-off mode) are what remains.
