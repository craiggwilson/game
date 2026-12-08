## Context

The item model today: `Item { archetype, condition, effects: Vec<ItemEffect>,
energy_modifier, slot: Option<Slot>, two_handed }`, with `EffectKind` as the
parameterized effect vocabulary (Potency, GrantAttack, Resistance,
ApplyPoison, RebuildShield, Purify, Stability) and `ItemEffect.when` carrying
trigger conditions. One hardcoded affinity (Balanced Alignment: physical +
magic equipped → +150‰ potency, folded at the combat potency point). The
offer pool is 8 items + 3 innate abilities, weighted by rarity.

Craig's scale requirement needs the item to become a **template**: slot ×
archetype × set × parameterized effects, where uniqueness comes from
combinations (overlap accepted) and sets are the content unit carrying
playstyle bonuses. The settled decisions (`brainstorming/rewards.md` §7):
Rust definitions, purely random offers. `EffectKind` already *is* the affix
vocabulary — parameterized, composable — so this change adds the set axis and
the catalog around it, not a parallel effect system.

## Decisions

Judgment calls made while working unsupervised, with how to reverse each.

1. **The affinity stays alongside set bonuses.** Balanced Alignment is an
   elemental *pairing* (physical + magic), not a gear family; folding it into
   the set system would distort both concepts. Two mechanics coexist: pairing
   affinity + set bonuses. Reversal: fold the affinity into a set once the
   catalog has sets that want it.
2. **`SetId` enum + a `catalog` module.** Sets are named Rust enum variants
   with definitions (name, threshold, bonus) in the catalog module — Craig's
   "Rust definitions" answer, with compile-time safety: a new set is a new
   variant plus its definition, and a typo'd membership cannot compile. Item
   definitions live in the catalog alongside the roster's existing item
   functions (which stay put, tested). Reversal: string ids if the enum ever
   chafes; unlikely.
3. **Bonus shapes v1: Potency, Stability, Resistance.** The minimum set that
   makes the demo sets meaningfully different — offense, defense, sustain —
   and every shape folds through an existing aggregation point
   (potency_bonus, net_stability_modifier, the resistance fold). More
   variants join with content. Reversal: adding a variant is one enum arm +
   one fold arm.
4. **One threshold per set in v1.** A set completes at a single count
   (2 for the demo sets); 2/4-piece tiers are a content-phase addition. Why:
   one dial per set keeps the demo honest and the fold simple. Reversal:
   thresholds become a list; the fold picks the highest completed tier.
5. **Single-item sets carry no bonus.** Their "bonus" *is* the item's unique
   power (Craig's requirement). Two demonstrate it: **Singularity** (Chaos
   Orb — the destabilizing Rare) and **Era 6 Relics** (Era 6 Elixir — the
   corruption arc's save item, Uncommon). Threshold 0 means no set bonus
   fires; the item's effects speak. Reversal: give them bonuses like any set.
6. **Set completion counts equipped items only.** Carried auras do not
   complete sets — consistent with the affinity's "equipped set" language and
   the backpack's loadout-identity rule. Consequence to know: slotless set
   members (Deep Sea Charm, and the new carry items) are aura-only members
   that never complete their set. Reversal: count carried members if the
   fiction ever wants it.
7. **Super-rare is Rare-tier weight for now.** Singularity demonstrates the
   single-item super-rare pattern at the existing Rare weight (1 vs 6/3); a
   dedicated super-rare tier is a content-phase dial when drop scarcity
   needs to go further. Reversal: one more Rarity variant + weight constant.
8. **The demo catalog** — 4 themed sets + 2 single-item sets, 18 items (the
   8 roster reassigned + 10 new). Membership table (magnitudes are demo
   tuning, balance constants, vetoable):

   **Massive Rift** — solar/lunar offense. Threshold 2 → +200‰ potency.
   | Item | Rarity | Slot | Archetype | Effect |
   |---|---|---|---|---|
   | Iron Sword (existing) | Common | Hand, 2-handed | Physical | Potency 150 |
   | Arcane Focus (existing) | Common | Hand | Magic | GrantAttack Solar 6 |
   | Rift Edge | Common | Hand | Physical | GrantAttack Solar 8 |
   | Lunar Signet | Common | Ring | Magic | GrantAttack Lunar 5 |
   | Riftwrath Focus | Uncommon | Hand | Magic | GrantAttack Solar 10 |

   **Deep Sea Connection** — stability/defense. Threshold 2 → +8 stability.
   | Item | Rarity | Slot | Archetype | Effect |
   |---|---|---|---|---|
   | Deep Sea Charm (existing) | Uncommon | carried | Magic | Stability 6 |
   | Lodestone (existing) | Uncommon | Body | Physical | Stability 10 |
   | Tidebound Ring | Uncommon | Ring | Magic | Stability 5 |
   | Abyssal Charm | Common | carried | Magic | Stability 3 |

   **Petrificant Guard** — resistance. Threshold 2 → +4 physical resistance.
   | Item | Rarity | Slot | Archetype | Effect |
   |---|---|---|---|---|
   | Wardstone (existing) | Uncommon | Necklace | Physical | Resistance Physical 3 |
   | Petrified Plate | Common | Body | Physical | Resistance Physical 2 |
   | Granite Signet | Common | Ring | Physical | Resistance Physical 2 |
   | Stonebound Charm | Uncommon | carried | Physical | Resistance Physical 3 |

   **Blightbound** — poison. Threshold 2 → +150‰ potency.
   | Item | Rarity | Slot | Archetype | Effect |
   |---|---|---|---|---|
   | Venom Vial (existing) | Common | Hand | Magic | ApplyPoison (base) |
   | Blight Ring | Uncommon | Ring | Magic | ApplyPoison (stronger) |
   | Plaguecharm | Common | carried | Magic | ApplyPoison (weaker) |

   **Singularity** — single-item, no bonus: Chaos Orb (existing, Rare,
   Artifact, Potency 250, destabilizing).
   **Era 6 Relics** — single-item, no bonus: Era 6 Elixir (existing,
   Uncommon, Magic, Purify).

   Overlap is demonstrated by the parameter spread (stability 3/5/6/10,
   potency 150/200/250, resistance 2/3/4) — similar items, distinct
   contributions. Reversal: the table is content; every row is a definition.
9. **`Item` gains a `set: SetId` field** — another call-site wave, but
   membership on the item keeps every fold simple (count equipped per set)
   versus identity lookups. Reversal: a catalog lookup by item identity if
   the field ever chafes.
10. **The pool grows 8 → 18; offers stay purely random.** Rarity weights are
    unchanged, so the draw composition shifts and the seed-0x55 arc shifts
    again (it moved with slots and the charm). Report, do not retune — the
    retuning discipline stands until Craig asks for it.

## Risks

- **The arc shifts again** — third consecutive change moving the seed-0x55
  trajectory (slots: 12 → 6 waves; charm: picks reshuffled). The report says
  how far; retuning stays deferred until Craig asks.
- **Set-bonus magnitudes are unproven tuning** — demo values, one-constant
  edits to change; expect a balance pass once the catalog grows.
- **Catalog growth is manual by design** — Rust definitions mean each item is
  a small hand-written block; that is the agreed trade (type safety, no
  loader) and the content phases inherit it.