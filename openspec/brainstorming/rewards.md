# Reward Inventory

Consolidated 2026-12-07: every thing the game wants to be able to reward,
gathered from the brainstorming docs, the synced specs, the core code, and the
2026-12-07 direction update (corruption as a live threat; combat RNG; reward
choice). This is a working list — mark it up, add to it, strike things out.

**Status legend**

- ✅ implemented in the core today
- 📐 specced (a synced spec requires it) but not yet rewardable
- 💡 concept in the lore docs, mechanics undefined
- 🆕 new from the 2026-12-07 direction (needs design; several need combat RNG)

---

## 1. Essence (automatic, on kill)

- ✅ **Solar / lunar essence** per defeated enemy, fed to the signature
  immediately mid-fight (`Reward { solar, lunar }` → `apply_reward`). A kill can
  cross the uniqueness threshold or corruption margin *during* battle.
- ✅ **Essence scaling**: equipped items' `energy_modifier` scales essence gains.
- 🆕 **Luck-scaled essence**: luck improves essence yields (needs the luck stat
  + RNG; see §4).

## 2. Items (currently scripted drops; future: choose 1-of-N)

### Effects an item can carry today (`EffectKind`)

- ✅ **Potency** — per-mille attack modifier (capped: +500‰ across equipped items).
- ✅ **Granted attack** — adds an attack of a damage type to the loadout
  (e.g. a solar strike).
- ✅ **Resistance** — flat per-type resistance (a vulnerability is a negative
  amount); immunity is resistance sufficient to zero the hit.
- ✅ **Apply poison** — afflicts the target (bypasses shields, ticks Health).
- ✅ **Rebuild shield** — gated: fires when a named shield is below a threshold.

### Item identity today

- ✅ **Archetypes** Physical / Magic / Artifact — each with a stability, weight,
  and energy-pressure profile (the stat identity, not a picked effect).
- ✅ **Condition** — items degrade permanently under corruption; `condition` is
  on the item.
- ✅ **Weight** — archetype weight against capacity; over-capacity drops are
  left behind.

### Reward candidates not built yet

- 📐 **Purification** — the `purify` rule exists (Corrupted → Blank, signature
  untouched) and the spec requires purification "through consumable items", but
  no item or effect can trigger it yet. *Becomes essential once corruption is a
  live threat.* Lore names the "Era 6 Elixir".
- 📐 **Stability-raising items as a picked effect** — stability comes only from
  archetype profiles today; there is no `EffectKind::Stability`. A direct
  stability lever would give players a corruption-management dial.
- 🆕 **Crit chance / crit damage item** — needs combat RNG (§4).
- 🆕 **Dodge chance item** — needs combat RNG; the lore already gestures at it
  ("energy pressure makes you harder to dodge").
- 🆕 **Stun-on-hit item** — needs combat RNG.
- 🆕 **Counterattack item** — needs combat RNG.
- 🆕 **Luck item** — improves reward offers/quality (§4); needs luck + RNG.
- 💡 **Condition repair / maintenance** — corruption rots items permanently and
  nothing can repair them; a repair reward is an obvious category (open question).
- ✅ **Artifact Shards** — lore: "rare, dangerous fragments that change your
  Main Concept". Mechanics defined by `meta-progression` (2026-12-08): drops by
  run depth (first at wave 8, then every 4), spent between runs on era relics
  and starting perks.

## 3. Set bonuses / affinities (automatic, from the loadout)

- ✅ **Balanced Alignment** — a matched physical+magic set grants +150‰ potency.
- 💡 **Massive Rift** — solar+lunar alignment: massive power, extreme
  corruption susceptibility (lore; would interact strongly with the live-threat
  corruption direction).
- 💡 **Deep Sea Connection** — ocean-layer items grant stability / "weightless".
- 💡 **Petrificant Guard** — stone items: massive defense, slower energy gain.

## 4. States and energy management (what rewards feed)

- ✅ **Uniqueness** — Blank → Unique at signature ≥ 100 with stability ≥ 60
  (permanent; the game's stated goal).
- ✅ **Transformation** — temporary +500‰ surge when crossing the threshold
  unstably (reverts after 3 ticks; can re-trigger).
- ✅ **Corruption** — signature above stability + 20: potency bonus per unstable
  point, permanent item degradation, loss of control. **2026-12-07 direction:
  corruption must be a live threat in real runs — watched and balanced.** Today
  it is unreachable at the frontends' base stability 100 (Uniqueness fires
  first, and corruption only engages from Blank); being made live now in
  `corruption-purification` (lower base stability → corruption-first ordering;
  purification charms + stability gear as the answers).
- ✅ **Purification rule** — exists, but see §2: nothing grants it yet.

## 5. Reward *selection* mechanics (the "reward choice" change)

- 🆕 **Choose 1-of-3 after victory** — confirmed 2026-12-07: the core loop says
  "win → *choose* a reward"; today drops are scripted and auto-equipped.
- 🆕 **Rarity tiers** shaping the offer pool — confirmed; milestones present
  better tiers (tier count still open).
- 🆕 **Choice every wave** — confirmed 2026-12-07: every wave offers a choice.
- 🆕 **Innate abilities at milestones** — some milestone waves present innate
  abilities (granted, not equipped); power comes from items and rewards, not
  levels (confirmed 2026-12-07: no leveling or XP).
- 🆕 **RNG for offer generation** — seeded, so runs stay reproducible per seed
  while offers vary (open question: seed per run? per wave?).
- 🆕 **Luck affects offers** — the luck stat raises offer quality/odds
  (2026-12-07 direction). Open: does luck also touch essence/drop rates?

## 6. Open questions — answered 2026-12-07 (kept for the record)

1. **"Level commonality"** — **No levels or XP.** Power comes from items and
   rewards; innate abilities can be granted at milestones (after a boss or era
   end). The Uniqueness Path stays the only progression.
2. **Offer shape** — **1-of-3, yes. Rarity tiers, yes. Choice every wave;
   milestones present better tiers; some milestones also present innate
   abilities.**
3. **Artifact Shards** — ✅ mechanics defined by `meta-progression`
    (2026-12-08, was *parked*): shards drop by how deep a run reaches (first at
    wave 8, then every 4) and spend between runs on permanent unlocks (era
    relics join the milestone offers; starting perks ride the innate machinery).
4. **Corruption threat** — *idk on the exact lever*, but **purification and
   stability rewards must exist so builds that walk the line can be balanced.**
   Being built now in `corruption-purification`: the chosen lever is lower
   frontends base stability (margin under the uniqueness threshold →
   corruption-first ordering), with purification charms and stability gear as
   the two answers.
5. **Repair** — **Fine as a reward category, but repairers give up other
   things** (a trade-off, not a free fix). Parked until after reward choice.
6. **RNG scope order** — **Combat RNG (crit/dodge/stun/counter/luck) is
   deferred for now; reward RNG only.** Purification first, reward choice
   afterwards.
## 7. Item-scale direction — answered 2026-12-07 (kept for the record)

Craig's request: scale the catalog from 7 items to hundreds-to-thousands,
organized into sets — every item belongs to a set, some sets are single-item
super-rare powerhouses, items are each somewhat unique (overlap acceptable),
sets target varying playstyles/builds with unique bonuses.

1. **Definition format** — **Rust definitions**: sets, affixes, and items as
   typed Rust consts expanded by code (balance.rs style). No data-file
   loader; the core stays pure. Content edits recompile.
2. **Offer bias** — **Purely random**: offers stay a pure function of the run
   seed and wave, so the reward-choice determinism guarantee is untouched.
   Set-targeted offers can join later once sets exist.
