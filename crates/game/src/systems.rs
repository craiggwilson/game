//! Core game systems.
//!
//! Each system is a thin wrapper over the pure rules in [`crate::rules`]:
//! it reads components, calls a pure function, and writes the result back.

use bevy::prelude::*;

use crate::balance;
use crate::battle::BattleCombatant;
use crate::components::{
    Backpack, Enemy, Equipment, Item, LunarEnergy, Player, SolarEnergy, Stability,
    TransformationKind, UniquenessState,
};
use crate::itemization;
use crate::rules::{self, CharacterStats};

/// Formation members the battle system can strike and be struck by.
///
/// Factored out because the query tuple (entity, mutable battle state, and
/// the two formation markers) is too complex to spell out inline.
type Formation<'w, 's> = Query<
    'w,
    's,
    (Entity, &'static mut BattleCombatant, &'static Enemy),
    (With<Enemy>, Without<Player>),
>;

/// The character tuple the uniqueness system resolves against: energy,
/// stability, the optional equipment and backpack components, and the
/// lifecycle state.
type UniquenessQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static SolarEnergy,
        &'static LunarEnergy,
        &'static Stability,
        Option<&'static Equipment>,
        Option<&'static Backpack>,
        &'static mut UniquenessState,
    ),
>;

/// The character tuple the corruption system resolves against: energy,
/// stability, the lifecycle state, and the optional (mutable) equipment and
/// backpack components.
type CorruptionQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static SolarEnergy,
        &'static LunarEnergy,
        &'static Stability,
        &'static mut UniquenessState,
        Option<&'static mut Equipment>,
        Option<&'static Backpack>,
    ),
>;

/// Advances every `Transformed` state by one run tick, reverting it to
/// `Blank` when its duration expires. Energy is untouched.
///
/// Currently wired to the `Update` schedule; a real run should drive this
/// per run step (e.g. per encounter) instead of per frame.
pub fn transform_tick_system(mut query: Query<&mut UniquenessState>) {
    for mut state in &mut query {
        if let Some(next) = rules::tick_transformed(&state) {
            *state = next;
        }
    }
}

/// The stats the lifecycle systems resolve against: the character's own
/// energy and stability, adjusted by the equipped loadout and the pack's
/// stability aura.
///
/// Physical gear raises effective stability; energy pressure rides on the
/// signature so it counts against stability the same way excess energy does.
/// Carried items fold their stability effects into the stability only — no
/// pressure, no loadout identity (design decision 3, `backpack`). With no
/// equipment this is exactly the character's own stats, so an unequipped
/// character resolves identically to before itemization.
fn loadout_stats(
    solar: i32,
    lunar: i32,
    base_stability: i32,
    equipped: &[Item],
    pack: &[Item],
) -> CharacterStats {
    let stability = itemization::effective_stability(base_stability, equipped, pack);
    let pressure = itemization::total_pressure(equipped);
    CharacterStats::new(solar + pressure, lunar, stability)
}

/// Transitions `Blank` characters across the uniqueness threshold.
///
/// The outcome depends on effective stability at the moment of crossing:
/// `Unique` or `Transformed`. The transformation kind follows the dominant
/// energy type.
pub fn uniqueness_system(mut query: UniquenessQuery) {
    for (solar, lunar, stability, equipment, backpack, mut state) in &mut query {
        let equipped: &[Item] = equipment.map_or(&[], |equipment| &equipment.items);
        let pack: &[Item] = backpack.map_or(&[], |backpack| &backpack.items);
        let stats = loadout_stats(solar.0, lunar.0, stability.0, equipped, pack);
        let kind = if solar.0 >= lunar.0 {
            TransformationKind::Solar
        } else {
            TransformationKind::Lunar
        };
        if let Some(next) =
            rules::uniqueness_transition(&state, &stats, kind, balance::DEFAULT_UNIQUE_ABILITY)
        {
            *state = next;
        }
    }
}

/// Runs the corruption state machine and degrades equipped items while the
/// character is corrupted.
///
/// Corruption risk compares the character's effective stability (base plus
/// the equipped loadout's modifier) against a signature carrying the
/// loadout's energy pressure. Degradation is permanent: recovery and
/// purification never restore item condition. Only `Blank` characters can
/// corrupt or recover, so `Unique` characters are immune by construction.
///
/// The purification hook runs last in the tick: an equipped or carried charm
/// cleanses the corruption at the end of it. Because the chain evaluates uniqueness
/// before corruption, the save lands on the following tick's uniqueness pass
/// — one tick behind [`crate::battle::Battle::resolve`], which purifies
/// mid-tick and saves in the same one.
pub fn corruption_system(mut query: CorruptionQuery) {
    for (solar, lunar, stability, mut state, mut equipment, backpack) in &mut query {
        let pack: &[Item] = backpack.map_or(&[], |backpack| &backpack.items);
        // The fold only reads the loadout and the pack, so its borrow ends
        // before the degrade step reborrows the equipment mutably.
        let stats = {
            let equipped: &[Item] = match &equipment {
                Some(equipment) => &equipment.items,
                None => &[],
            };
            loadout_stats(solar.0, lunar.0, stability.0, equipped, pack)
        };
        if let Some(equipment) = &mut equipment {
            let rate = if matches!(*state, UniquenessState::Corrupted) {
                stats.degradation_rate()
            } else {
                0
            };
            // Degradation folds through the equipment only: pack items keep
            // full condition (design decision 4, `backpack`).
            rules::degrade_items(&mut equipment.items, rate);
        }
        if let Some(next) = rules::corruption_transition(&state, &stats) {
            *state = next;
        }
        if let Some(equipment) = &equipment
            && let Some(next) = rules::purify_equipped(&state, equipment.items.iter().chain(pack))
        {
            *state = next;
        }
    }
}

/// Advances one round of a 1-vs-N battle over components.
///
/// The exchange is what the components own: poison ticks on everyone still
/// standing, the player fires its whole loadout at the formation, and every
/// survivor fires its own loadout back. An enemy at zero Health stops
/// fighting, which is how it leaves the formation.
///
/// Each of the player's attacks re-targets the frontmost *survivor*, so a
/// kill carries the rest of the volley onto the next enemy instead of
/// fizzling — the same carry-over the pure loop in [`crate::battle`] does.
///
/// Damage here is raw potency: the energy factor comes from the lifecycle
/// systems above, not from the exchange itself.
///
/// Essence from a defeat and the energy/lifecycle tick are separate
/// concerns already covered by [`corruption_system`] and the reward rules.
/// Like the other state systems here, this is wired to `Update`; a real run
/// should drive it per battle step instead of per frame.
pub fn battle_round_system(
    mut player: Query<(&mut BattleCombatant, &Player), With<Player>>,
    mut enemies: Formation,
) {
    // Frontmost first: formation order decides who gets struck, whatever
    // order the entities happened to spawn in.
    let mut order: Vec<(Entity, usize)> = enemies
        .iter()
        .map(|(entity, _, enemy)| (entity, enemy.index))
        .collect();
    order.sort_unstable_by_key(|(_, index)| *index);

    let Some((mut combatant, _)) = player.iter_mut().next() else {
        return;
    };

    combatant.tick_poison();
    for (_, mut enemy, _) in enemies.iter_mut() {
        enemy.tick_poison();
    }

    // The whole loadout fires, each attack re-targeting the frontmost
    // survivor so a kill carries the rest of the volley forward.
    let attacks = combatant.attacks.clone();
    for attack in attacks {
        let Some(frontmost) = frontmost(&order, &enemies) else {
            // The formation is gone; the rest of the volley ends here.
            break;
        };
        let Ok((_, mut target, _)) = enemies.get_mut(frontmost) else {
            break;
        };
        target.apply_damage(attack.damage_type, attack.potency);
    }

    for (_, enemy, _) in enemies.iter() {
        if enemy.health.current <= 0 {
            continue;
        }
        // Copied out so the player can be mutated while the loadout is
        // iterated.
        let attacks = enemy.attacks.clone();
        for attack in attacks {
            combatant.apply_damage(attack.damage_type, attack.potency);
        }
    }
}

/// The entity of the frontmost enemy still standing, if any.
fn frontmost(order: &[(Entity, usize)], enemies: &Formation) -> Option<Entity> {
    order.iter().find_map(|(entity, _)| {
        enemies
            .get(*entity)
            .is_ok_and(|(_, enemy, _)| enemy.health.current > 0)
            .then_some(*entity)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::{Attack, BattleCombatant, DamageType, PoisonStatus};
    use crate::components::{Backpack, Equipment, Item, ItemArchetype, Player, SetId, Slot};
    use crate::items::{EffectKind, ItemEffect};

    fn character_app() -> App {
        let mut app = App::new();
        app.add_systems(
            Update,
            (transform_tick_system, uniqueness_system, corruption_system).chain(),
        );
        app
    }

    fn battle_app() -> App {
        let mut app = App::new();
        app.add_systems(Update, battle_round_system);
        app
    }

    #[test]
    fn uniqueness_system_promotes_a_stable_character_to_unique() {
        let mut app = character_app();
        let entity = app
            .world_mut()
            .spawn((
                SolarEnergy(60),
                LunarEnergy(60),
                Stability(70),
                UniquenessState::Blank,
            ))
            .id();
        app.update();
        assert!(matches!(
            app.world().get::<UniquenessState>(entity),
            Some(UniquenessState::Unique { .. })
        ));
    }

    #[test]
    fn uniqueness_system_transforms_an_unstable_character() {
        let mut app = character_app();
        let entity = app
            .world_mut()
            .spawn((
                SolarEnergy(80),
                LunarEnergy(40),
                Stability(10),
                UniquenessState::Blank,
            ))
            .id();
        app.update();
        assert_eq!(
            app.world().get::<UniquenessState>(entity),
            Some(&UniquenessState::Transformed {
                kind: TransformationKind::Solar,
                ticks: balance::TRANSFORMED_TICKS,
            })
        );
    }

    #[test]
    fn transform_tick_system_expires_a_transformation() {
        let mut app = character_app();
        let entity = app
            .world_mut()
            .spawn((
                SolarEnergy(0),
                LunarEnergy(0),
                Stability(50),
                UniquenessState::Transformed {
                    kind: TransformationKind::Lunar,
                    ticks: 1,
                },
            ))
            .id();
        app.update();
        assert_eq!(
            app.world().get::<UniquenessState>(entity),
            Some(&UniquenessState::Blank)
        );
    }

    #[test]
    fn corruption_system_enters_and_degrades_equipped_items() {
        let mut app = character_app();
        let entity = app
            .world_mut()
            .spawn((
                SolarEnergy(41),
                LunarEnergy(20),
                Stability(40),
                UniquenessState::Blank,
                Equipment {
                    items: vec![Item::new(
                        10,
                        ItemArchetype::Magic,
                        SetId::Singularity,
                        Some(Slot::Body),
                    )],
                },
            ))
            .id();
        app.update();
        // The magic item's 4 pressure lifts the signature to 65, one point
        // past the margin over stability 40: corrupted. Degradation only
        // applies while already corrupted, so it lands on the next tick.
        assert_eq!(
            app.world().get::<UniquenessState>(entity),
            Some(&UniquenessState::Corrupted)
        );
        app.update();
        // 25 points unstable (65 vs 40): rate = 1 + 25/10 = 3 per tick.
        let condition = app
            .world()
            .get::<Equipment>(entity)
            .and_then(|equipment| equipment.items.first().map(|item| item.condition));
        assert_eq!(condition, Some(97));
    }

    #[test]
    fn corruption_system_recovers_without_restoring_items() {
        let mut app = character_app();
        let entity = app
            .world_mut()
            .spawn((
                SolarEnergy(40),
                LunarEnergy(20),
                Stability(40),
                UniquenessState::Corrupted,
                Equipment {
                    items: vec![Item {
                        archetype: ItemArchetype::Physical,
                        condition: 50,
                        effects: Vec::new(),
                        energy_modifier: 10,
                        set: SetId::Singularity,
                        slot: Some(Slot::Body),
                        two_handed: false,
                    }],
                },
            ))
            .id();
        app.update();
        // The physical item's +5 stability lifts effective stability to 45,
        // so signature 60 is back within the margin: recovered to Blank. The
        // tick ran while still corrupted (15 points unstable, rate 2), so the
        // condition dropped to 48 and recovery did not restore it.
        assert_eq!(
            app.world().get::<UniquenessState>(entity),
            Some(&UniquenessState::Blank)
        );
        let condition = app
            .world()
            .get::<Equipment>(entity)
            .and_then(|equipment| equipment.items.first().map(|item| item.condition));
        assert_eq!(condition, Some(48));
    }

    /// A slotless magic charm carrying one stability effect, for the carry
    /// aura tests. Singularity never completes, so the fixture stays out of
    /// set-bonus math.
    fn carried_charm(stability: i32) -> Item {
        Item {
            archetype: ItemArchetype::Magic,
            condition: 100,
            effects: vec![ItemEffect {
                kind: EffectKind::Stability(stability),
                when: None,
            }],
            energy_modifier: 0,
            set: SetId::Singularity,
            slot: None,
            two_handed: false,
        }
    }

    #[test]
    fn a_carried_stability_aura_shifts_the_corruption_line() {
        let mut app = character_app();
        let entity = app
            .world_mut()
            .spawn((
                SolarEnergy(41),
                LunarEnergy(20),
                Stability(40),
                UniquenessState::Blank,
                Backpack {
                    items: vec![carried_charm(25)],
                },
            ))
            .id();
        app.update();
        // Signature 61 would corrupt at stability 40 (margin 60); the
        // carried aura lifts effective stability to 65, and the pack
        // contributes no pressure of its own.
        assert_eq!(
            app.world().get::<UniquenessState>(entity),
            Some(&UniquenessState::Blank)
        );
    }

    #[test]
    fn carried_items_add_no_energy_pressure() {
        let mut app = character_app();
        let entity = app
            .world_mut()
            .spawn((
                SolarEnergy(38),
                LunarEnergy(20),
                Stability(40),
                UniquenessState::Blank,
                Backpack {
                    items: vec![carried_charm(0)],
                },
            ))
            .id();
        app.update();
        // Signature 58 stays within the margin of 60: the magic item's
        // pressure (4) rides the signature only while equipped, so carrying
        // it — stability effect and all — leaves the line untouched.
        assert_eq!(
            app.world().get::<UniquenessState>(entity),
            Some(&UniquenessState::Blank)
        );
    }

    #[test]
    fn pack_items_do_not_degrade() {
        let mut app = character_app();
        let entity = app
            .world_mut()
            .spawn((
                SolarEnergy(41),
                LunarEnergy(20),
                Stability(40),
                UniquenessState::Corrupted,
                Backpack {
                    items: vec![Item::new(
                        0,
                        ItemArchetype::Magic,
                        SetId::Singularity,
                        Some(Slot::Body),
                    )],
                },
            ))
            .id();
        app.update();
        // Corrupted and 21 points unstable: equipped items would rot at
        // rate 3, but the pack is safe storage — the carried item keeps
        // full condition (design decision 4, `backpack`).
        let condition = app
            .world()
            .get::<Backpack>(entity)
            .and_then(|backpack| backpack.items.first().map(|item| item.condition));
        assert_eq!(condition, Some(100));
    }

    /// Spawns a player and one enemy into a battle app.
    fn spawn_battle(
        app: &mut App,
        player: BattleCombatant,
        foe: BattleCombatant,
    ) -> (Entity, Entity) {
        let player_entity = app.world_mut().spawn((Player, player)).id();
        let foe_entity = app.world_mut().spawn((Enemy { index: 0 }, foe)).id();
        (player_entity, foe_entity)
    }

    #[test]
    fn battle_round_system_exchanges_strikes_over_components() {
        let mut app = battle_app();
        // The player outguns the foe, whose shield absorbs the first hit.
        let (player_entity, foe_entity) = spawn_battle(
            &mut app,
            BattleCombatant::new(20, 8, 8, 12),
            BattleCombatant::new(20, 8, 8, 3),
        );
        app.update();

        let foe = app.world().get::<BattleCombatant>(foe_entity).expect("foe");
        // 12 power against an 8-point physical shield: the shield breaks and
        // 4 carries into Health.
        assert_eq!(foe.physical_shield.current, 0);
        assert_eq!(foe.health.current, 16);
        // The counterattack chipped the player's physical shield.
        let player = app
            .world()
            .get::<BattleCombatant>(player_entity)
            .expect("player");
        assert_eq!(player.physical_shield.current, 5);
        assert_eq!(player.health.current, 20);
    }

    #[test]
    fn battle_round_system_targets_the_frontmost_enemy() {
        let mut app = battle_app();
        let player_entity = app
            .world_mut()
            .spawn((Player, BattleCombatant::new(20, 8, 8, 12)))
            .id();
        // Spawned back to front so the sort, not the spawn order, decides.
        let rear = app
            .world_mut()
            .spawn((Enemy { index: 1 }, BattleCombatant::new(20, 8, 8, 3)))
            .id();
        let front = app
            .world_mut()
            .spawn((Enemy { index: 0 }, BattleCombatant::new(20, 8, 8, 3)))
            .id();
        app.update();

        let front = app.world().get::<BattleCombatant>(front).expect("front");
        let rear = app.world().get::<BattleCombatant>(rear).expect("rear");
        assert_eq!(front.physical_shield.current, 0);
        assert_eq!(rear.physical_shield.current, 8);
        let player = app
            .world()
            .get::<BattleCombatant>(player_entity)
            .expect("player");
        // Both survivors struck back.
        assert_eq!(player.physical_shield.current, 2);
    }

    #[test]
    fn battle_round_system_ticks_poison_past_the_shields() {
        let mut app = battle_app();
        let mut poisoned = BattleCombatant::new(20, 8, 20, 3);
        poisoned.poison = Some(PoisonStatus {
            damage_per_tick: 4,
            rounds: 2,
        });
        // A 20-point physical shield fully absorbs the player's 12-power
        // strike, so the only Health loss is the poison tick.
        let (_, foe_entity) = spawn_battle(&mut app, BattleCombatant::new(20, 8, 8, 12), poisoned);
        app.update();

        let foe = app.world().get::<BattleCombatant>(foe_entity).expect("foe");
        assert_eq!(foe.health.current, 16);
        assert_eq!(foe.physical_shield.current, 8);
        // The status spent one of its rounds.
        assert_eq!(foe.poison.map(|status| status.rounds), Some(1));
    }

    #[test]
    fn battle_round_system_fires_the_whole_loadout() {
        let mut app = battle_app();
        // Two attacks, and both land on the frontmost foe in one round.
        let mut combatant = BattleCombatant::new(20, 8, 8, 0);
        combatant.attacks = vec![
            Attack {
                damage_type: DamageType::Physical,
                potency: 10,
            },
            Attack {
                damage_type: DamageType::Solar,
                potency: 10,
            },
        ];
        let (_, foe_entity) = spawn_battle(&mut app, combatant, BattleCombatant::new(20, 8, 8, 3));
        app.update();

        let foe = app.world().get::<BattleCombatant>(foe_entity).expect("foe");
        // Each 10-power attack breaks its own 8-point shield and carries 2
        // through to Health.
        assert_eq!(foe.physical_shield.current, 0);
        assert_eq!(foe.magical_shield.current, 0);
        assert_eq!(foe.health.current, 16);
    }

    #[test]
    fn battle_round_system_ignores_a_fallen_enemy() {
        let mut app = battle_app();
        let player_entity = app
            .world_mut()
            .spawn((Player, BattleCombatant::new(20, 8, 8, 12)))
            .id();
        let mut fallen = BattleCombatant::new(20, 8, 8, 50);
        fallen.health.current = 0;
        app.world_mut().spawn((Enemy { index: 0 }, fallen));
        app.update();

        // A foe at zero Health has left the formation, so it never strikes.
        let player = app
            .world()
            .get::<BattleCombatant>(player_entity)
            .expect("player");
        assert_eq!(player.physical_shield.current, 8);
        assert_eq!(player.health.current, 20);
    }
}
