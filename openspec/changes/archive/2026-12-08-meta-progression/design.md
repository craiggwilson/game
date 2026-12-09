## Context

The core loop is settled: generated waves → 1-of-3 reward choice (purely
random, seeded) → corruption threat → death ends the run. Everything
persistent today lives *within* a run — signature, Unique state, innates,
item condition — and all of it resets at death. There is no save layer:
the text example's `Run` struct is in-memory, and the core has no serde.

The lore supplies the meta layer's raw material (`brainstorming/
mechanics_and_lore.md`, `rewards.md`):

- **Artifact Shards** — "rare, dangerous fragments that change your Main
  Concept." Lore-only, mechanics undefined, parked in `rewards.md` §6.3.
- **Eras** — Era 6 (the Elixir, corruption) and Era 8 (Ocean Layers, Deep
  Sea) are canon; node types (Forest, Cave, Rift, Ocean Layer) gesture at
  deeper strata. "Discovered era weapons" (Craig) fits relics of the eras a
  run reaches.
- **The Uniqueness Path** — Blank → Unique is the character's arc, and the
  game's stated goal. It stays a *within-run* arc in v1; the meta layer
  grows the character's options, not its state.

Exploration with Craig (2026-12-08) settled the three structural decisions
(1–3 below); the rest is judgment recorded for veto.

## Decisions

Judgment calls made while working unsupervised, with how to reverse each.

1. **Death resets the character; the save slot persists** *(Craig,
   exploration)*. Classic roguelite: runs stay attempts, the meta grows
   options. Reversal: a persisting-character design would change run
   meaning — a different change.
2. **Discovery feeds currency: Artifact Shards** *(Craig, exploration)*.
   Deep runs drop shards (the parked lore concept earns its mechanics);
   shards spend on unlocks between runs. Discovery is the flavor of
   earning, spending the agency. Reversal: pure-discovery or pure-currency
   economies.
3. **v1 ships items + perks; characters are v2** *(Craig, exploration)*.
   Relics are the delivery mechanism for the catalog north star; perks ride
   the innate machinery almost for free; characters need the most new
   machinery and land better once the spend screen exists. Reversal: scope
   moves.
4. **What unlocks are: six era relics + the three innates as perks.** The
   base 42-item pool is untouched; relics are *new* definitions that exist
   in the catalog but are never offered until unlocked, then join the
   milestone pool. Each relic is its own single-item set (threshold 0, no
   bonus — the item's effects are the set, the Singularity/Riftheart
   pattern), so "every item belongs to a set" holds. Perks are the existing
   `InnateAbility` grants (Dawnmark, Stillheart, Emberstone) offered as
   run-start choices instead of milestone draws. Why: the settled offer
   composition stays intact, relics are literally "discovered era weapons,"
   and perks add zero new math. Reversal: gate existing catalog items
   instead (shrinks the base pool); a new perk catalog.
5. **The relic table** (decision 8 style — every row vetoable). Magnitudes
   sit above the catalog's averages: these are discoveries. Era 6 and 8 are
   canon; the others are invented placeholders the lore can reclaim.
   Rarity displays as Rare; relics join the milestone pool at Rare weight
   (decision 10).

   | Relic | Era | Slot | Archetype | Effect | Cost |
   |---|---|---|---|---|---|
   | Era 1 Keystone | Era 1 — first stone | Body | Physical | Physical resistance +4 | 3 |
   | Era 4 Fang | Era 4 — blight | Hand | Magic | Poison 4/tick × 3 | 4 |
   | Era 6 Remedy | Era 6 — corruption | Ring | Magic | Purify + stability +5 | 4 |
   | Era 7 Sunfire | Era 7 — rift fire | Hand | Artifact | Solar strike 12, energy +10 | 5 |
   | Era 8 Tideheart | Era 8 — ocean layers | Necklace | Magic | Stability +10 | 5 |
   | Era 9 Moonglass | Era 9 — veiled moon | Ring | Magic | Lunar resistance +4 | 3 |

   **Era 6 Remedy is the catalog's first two-effect item** — the schema
   already carries `Vec<ItemEffect>`; no precedent yet, so it is called out
   here. Reversal: split it, or retune any row.
6. **The perk table.** Costs sit at the cheap end: the first unlock should
   land after one or two runs.

   | Perk | Grant (existing innate) | Cost |
   |---|---|---|
   | Dawnmark | +10% attack potency | 2 |
   | Stillheart | +8 stability | 2 |
   | Emberstone | +5% attack potency, +4 stability | 3 |

   Reversal: costs, or new perk definitions later.
7. **Shard drops: first at wave 8, one every 4 waves after** (8, 12, 16,
   …) — balance constants `SHARD_FIRST_DROP`/`SHARD_EVERY`, earned as a
   pure function of waves reached (`meta::shards_earned`) and credited at
   run end. The example may display discovery moments at drop waves
   (presentation, not state). Why 8: the current arc dies near wave 12, so
   a typical run earns ~2 shards — enough to bootstrap, slow enough to
   matter. Reversal: any constant or rule (e.g., depth-scaled amounts).
8. **Save shape and IO: core stays pure; the example owns the file.** Core
   holds plain data — `SaveSlot { shards, unlocked_relics, unlocked_perks }`
   with `RelicId`/`PerkId` enums and compile-time anchors (the
   `catalog::definition` pattern) — plus pure functions (earnings, spend
   rules). No serde in the core crate. The text example persists the slot
   to `savegame.json` using `serde`/`serde_json` as **dev-dependencies**
   (examples only; the lib and its purity are untouched). One save slot in
   v1; the prototype reads the same shape later. Reversal: in-memory-only
   session save; a hand-rolled format; multiple slots now.
9. **Perk mechanics: a chosen perk is an innate granted at run start.** The
   example pushes it into the run's innate list; combat and corruption fold
   it through `innate_potency`/`innate_stability` exactly as a milestone
   innate does. No new fold, no new effect kind. Reversal: a new perk shape
   with its own fold.
10. **Pool integration keeps determinism.** `offer_rewards` gains the
    unlocked-relic set as an input: offers are a pure function of (seed,
    wave, unlocks) — the same triple always produces the same offers, and
    the `reward-choice` spec's determinism requirement is MODIFIED to say
    so. Locked relics are never offered; the base 42 are always offered;
    unlocked relics join the milestone pool at Rare weight (they are
    discoveries, presented at better tiers like the other powerhouses).
    Reversal: relics in the ordinary pool; a different weight.
11. **The sanctum loop lives in the text example.** run → defeat → summary
    (waves reached, shards earned) → spend menu (shards balance; buy
    relics/perks; choose a perk; start the next run) → repeat until quit.
    A fresh save's first run is byte-identical to today's arc (no unlocks
    yet). The prototype is deferred. Reversal: prototype-first.
12. **Era is flavor in v1.** Relics carry their era in name and blurb;
    runs do not descend through era strata. Era-stratified waves are a
    wave-generation behavior change with its own spec delta — a companion
    change, not this one. Reversal: fold strata in (much bigger).

## Risks

- **The example's `main` is restructured** around the loop — the biggest
  presentation-side work; the core stays pure and testable.
- **The arc may move again** once perks/relics strengthen runs (deeper runs
  earn more shards — a bootstrapping spiral). Fresh-save first runs are
  unchanged; later runs are reported, not retuned (standing discipline).
- **The save format is v1-stable by intent, not by design** — one slot, one
  file, no migration story yet.
- **A two-effect item sets a precedent** (Era 6 Remedy) — if it reads wrong
  in play, splitting it is a one-line change.