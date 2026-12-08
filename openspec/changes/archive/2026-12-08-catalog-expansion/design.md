## Context

The `item-sets` architecture shipped: `Item { archetype, condition, effects,
energy_modifier, slot: Option<Slot>, two_handed, set: SetId }`, a `catalog`
module whose `definition` is the compile-time anchor for every `SetId`, and set
bonuses folding into the three existing aggregation points (combat potency, net
stability modifier, resistance profile). The demo catalog is 6 sets / 18 items.

Two mechanics constrain what content can mean, and the batch respects both:

- **Passive effects fold from the pack; triggered effects do not.** Potency,
  granted attacks, resistance, stability, and purify chain the backpack
  (`battle.rs`); `ApplyPoison` and `RebuildShield` are `is_triggered` and fire
  from equipped items only. So a carry item is meaningful only with a passive
  effect, and poison/shield items belong in slots. (The existing carried
  Plaguecharm is the known exception; fixing it joins the active-use pass.)
- **Set completion counts equipped items only.** A carried member never
  completes its set, so carry items are auras and spares, not set-builders.

The offer pool draws purely random (settled): Common weight 6, Uncommon 3,
Rare 1 per entry; Rare joins at milestones. Growing the pool shifts the
seed-0x55 draw composition.

## Decisions

Judgment calls made while working unsupervised, with how to reverse each.

1. **The taxonomy: playstyle families from the existing lore.** Craig's
   direction ("propose from existing lore"). The game's mechanics support five
   playstyle families — burst offense, mitigation (resistance), sustain
   (stability/purify), attrition (poison), utility (shield rebuild) — plus
   single-item super-rare powerhouses. The demo catalog covered offense (Massive
   Rift), physical resistance (Petrificant), stability (Deep Sea), purify (Era
   6 Relics), poison (Blightbound), and two single-item sets. This batch fills
   the gaps: pure-solar offense, lunar resistance, solar resistance + shield
   utility, a stronger poison lineage, a purify-forward sustain set, and a
   second super-rare. Reversal: the taxonomy is content; sets can be retargeted.

2. **Stay entirely on the existing schema.** No new `SetBonus` shapes (still
   Potency/Stability/Resistance), no new `EffectKind`s, no new mechanic. Every
   new item is a composition of the seven existing effects. Why: a content phase
   should prove the schema scales, not extend it; a new bonus shape or effect
   kind is an architecture change with its own folds and tests. Reversal: a new
   shape/kind is a separate change (e.g. a poison-amp or shield-set bonus).

3. **Carry items get passive effects only.** The four new carry auras carry
   potency/resistance/stability (all pack-folding). No carried poison or shield
   (they would not fire until active-use lands). Why: design decision above — a
   carried triggered effect is inert, so it would be a dead offer. Reversal:
   carried triggered items once the active-use pass makes them fire.

4. **Fill the empty helmet and boots slots.** The demo catalog never used
   Helmet or Boots. This batch adds Nightsky Helm (helmet) and Calmstone Boots
   (boots), so all six slots appear in the catalog. Why: the slot set is defined
   but half-empty; content should exercise it. Reversal: move them to other
   slots if the distribution chafes.

5. **Two single-item super-rare powerhouses total.** Singularity (Chaos Orb,
   existing) and the new Riftheart, both Rare-tier, no set bonus — the item's
   effects are the set. Era 6 Relics (Uncommon) is the third single-item set,
   the sustain save. Why: Craig's "some sets are single-item super-rare
   powerhouses"; two Rares demonstrate the pattern at the existing weight. A
   dedicated super-rare tier stays a later dial. Reversal: add Rares or a tier.

6. **Magnitudes are demo tuning, in the established ranges.** Potency effects
   80–130 (set bonuses 150–180), granted attacks 5–10, stability 2–6,
   resistance 1–3, poison ticks 2–4, resistance set bonuses 3. Every magnitude
   is a balance constant or a `forged` argument — one-line edits. The tables
   below are content; veto any row. Reversal: retune constants/items.

7. **Pool growth shifts the arc; report, do not retune.** 18 → 42 entries is a
   large composition shift on top of the slots/charm/sets moves. The standing
   discipline holds: report the new trajectory, leave retuning to a balance pass
   Craig asks for. Reversal: a balance pass.

8. **The batch: six sets, 24 items.** The tables below are the deliverable.
   Rarity spread: 12 Common / 11 Uncommon / 1 Rare (new). Membership per set
   below. Reversal: every row is a definition; add, drop, or re-tune freely.

9. **The change carries `skip_specs: true` — it modifies no specs.** Every
   addition is content under an existing requirement: sets are already
   "catalog content data" (itemization), a Resistance set bonus takes any
   damage type, `RebuildShield` is already specified in item-combat, and carry
   auras fold the backpack's "explicit effects." There is no honest behavioral
   delta to write, and OpenSpec provides `skip_specs` for changes that
   intentionally modify no specs. Reversal: if the content phase should be
   visible in the spec history, add a catalog-coverage requirement instead.

## The catalog

### Cinderfall Pact — pure-solar burst offense
Threshold 2 → **Potency +180‰**. Lore: the solar signature's falling cinders.

| Item | Rarity | Slot | Archetype | Effect |
|---|---|---|---|---|
| Emberlash Focus | Uncommon | Hand | Magic | GrantAttack Solar 9 |
| Emberwrath Sigil | Uncommon | Body | Magic | Potency 120 |
| Cinderfall Edge | Common | Hand | Physical | GrantAttack Solar 7 |
| Ashen Signet | Uncommon | Ring | Magic | GrantAttack Solar 5 |
| Cindertouch Charm | Common | carried | Magic | Potency 80 (aura) |

### Moonveil Wards — lunar resistance
Threshold 2 → **Resistance +3 Lunar**. Lore: the lunar signature's veil.

| Item | Rarity | Slot | Archetype | Effect |
|---|---|---|---|---|
| Umbral Wardstone | Uncommon | Necklace | Physical | Resistance Lunar 3 |
| Moonveil Plate | Common | Body | Physical | Resistance Lunar 2 |
| Veiled Signet | Common | Ring | Physical | Resistance Lunar 2 |
| Nightsky Helm | Common | **Helmet** | Physical | Resistance Lunar 2 |
| Moonmist Charm | Common | carried | Magic | Resistance Lunar 1 (aura) |

### Stillwater Vigil — corruption sustain
Threshold 2 → **Stability +7**. Lore: still water, a vigil against corruption
(echoes Stillheart and Deep Sea). The set's purify is a second save option
beside Era 6 Relics.

| Item | Rarity | Slot | Archetype | Effect |
|---|---|---|---|---|
| Vigil Plate | Uncommon | Body | Physical | Stability 6 |
| Purifying Locket | Uncommon | Necklace | Magic | Purify |
| Stillwater Signet | Common | Ring | Magic | Stability 4 |
| Calmstone Boots | Common | **Boots** | Physical | Stability 3 |
| Still Charm | Common | carried | Magic | Stability 2 (aura) |

### Venomsoak Regalia — stronger poison attrition
Threshold 2 → **Potency +150‰** (the poison capstone, shared with Blightbound;
the items differ). Lore: venom-soaked regalia, a heavier blight lineage. All
equipped — poison is triggered and would not fire from the pack.

| Item | Rarity | Slot | Archetype | Effect |
|---|---|---|---|---|
| Regal Venom | Uncommon | Hand | Magic | ApplyPoison { tick 3, rounds 4 } |
| Venomsoak Band | Uncommon | Ring | Magic | ApplyPoison { tick 3, rounds 3 } |
| Toadstone Sigil | Uncommon | Body | Magic | ApplyPoison { tick 2, rounds 4 } |
| Adderfocus | Common | Hand | Magic | ApplyPoison { tick 2, rounds 3 } |

### Emberguard Aegis — solar resistance + shield utility
Threshold 2 → **Resistance +3 Solar**. Lore: an aegis guarding the rift's solar
fire. The first catalog use of `RebuildShield` (equipped, triggered).

| Item | Rarity | Slot | Archetype | Effect |
|---|---|---|---|---|
| Emberguard Plate | Uncommon | Body | Physical | Resistance Solar 2 |
| Aegis of Embers | Uncommon | Hand | Artifact | RebuildShield { 4, Physical } |
| Cinderward Signet | Common | Ring | Physical | Resistance Solar 2 |
| Emberward Charm | Common | carried | Magic | Resistance Solar 1 (aura) |

### Riftheart — single-item super-rare powerhouse
Threshold 0 → **no set bonus** (the item's effects are the set). The second
Rare-tier single-item powerhouse after Singularity.

| Item | Rarity | Slot | Archetype | Effect |
|---|---|---|---|---|
| Riftheart | **Rare** | Hand | Artifact | Potency 300, energy_modifier 40 (destabilizing) |

### Slot and carry coverage after the batch
All six slots appear (Hand, Ring, Body, Necklace, **Helmet**, **Boots**). Eight
carry items total (four existing + four new auras), all passive. Damage-type
resistance now spans Physical (Petrificant), Lunar (Moonveil), and Solar
(Emberguard); Poison remains enemy-side only.

## Risks

- **The arc shifts again** — the fourth consecutive change moving seed-0x55
  (slots, charm, sets, now a 18→42 pool). Report the trajectory; retuning stays
  deferred until Craig asks.
- **Magnitudes are unproven tuning** — demo values one constant from any change;
  expect a balance pass once the catalog grows further.
- **Poison and shield items are equipped-only** — a Venomsoak or Emberguard pick
  that lands in the pack does nothing until swapped in (the manage phase) or
  active-use lands. That is the schema's honest limit, not a defect.
- **Catalog growth is manual by design** — Rust definitions mean each item is a
  hand-written block; that is the agreed trade (type safety, no loader), and
  later content phases inherit it.