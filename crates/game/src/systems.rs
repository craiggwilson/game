//! Core game systems.
//!
//! Each system is a thin wrapper over the pure rules in [`crate::rules`]:
//! it reads components, calls a pure function, and writes the result back.

use bevy::prelude::*;

use crate::balance;
use crate::components::{
    Equipment, Health, LunarEnergy, SolarEnergy, Stability, TransformationKind, UniquenessState,
};
use crate::rules::{self, CharacterStats};

/// Sets up the initial game state.
pub fn setup(mut commands: Commands) {
    // Spawn a player entity for testing
    commands.spawn((crate::components::Player, Health::new(100)));
}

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

/// Transitions `Blank` characters across the uniqueness threshold.
///
/// The outcome depends on stability at the moment of crossing: `Unique` or
/// `Transformed`. The transformation kind follows the dominant energy type.
pub fn uniqueness_system(
    mut query: Query<(&SolarEnergy, &LunarEnergy, &Stability, &mut UniquenessState)>,
) {
    for (solar, lunar, stability, mut state) in &mut query {
        let stats = CharacterStats::new(solar.0, lunar.0, stability.0);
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
/// Degradation is permanent: recovery and purification never restore item
/// condition. Only `Blank` characters can corrupt or recover, so
/// `Unique` characters are immune by construction.
pub fn corruption_system(
    mut query: Query<(
        &SolarEnergy,
        &LunarEnergy,
        &Stability,
        &mut UniquenessState,
        Option<&mut Equipment>,
    )>,
) {
    for (solar, lunar, stability, mut state, equipment) in &mut query {
        let stats = CharacterStats::new(solar.0, lunar.0, stability.0);
        if let Some(mut equipment) = equipment {
            let rate = if matches!(*state, UniquenessState::Corrupted) {
                stats.degradation_rate()
            } else {
                0
            };
            rules::degrade_items(&mut equipment.items, rate);
        }
        if let Some(next) = rules::corruption_transition(&state, &stats) {
            *state = next;
        }
    }
}

/// A simple system that ticks every frame.
pub fn tick(mut query: Query<&mut Health>) {
    // Placeholder: just verify we can access components.
    for mut health in &mut query {
        // Example logic: slowly regenerate health
        if health.current < health.max {
            health.current = (health.current + 1).min(health.max);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::{Equipment, Item};

    fn character_app() -> App {
        let mut app = App::new();
        app.add_systems(
            Update,
            (transform_tick_system, uniqueness_system, corruption_system).chain(),
        );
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
                    items: vec![Item::new(10)],
                },
            ))
            .id();
        app.update();
        // Signature 61 is one point past the margin: corrupted. Degradation
        // only applies while already corrupted, so it lands on the next
        // tick.
        assert_eq!(
            app.world().get::<UniquenessState>(entity),
            Some(&UniquenessState::Corrupted)
        );
        app.update();
        // 21 points unstable (61 vs 40): rate = 1 + 21/10 = 3 per tick.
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
                        energy_modifier: 10,
                        condition: 50,
                    }],
                },
            ))
            .id();
        app.update();
        // Signature 60 is within the margin: recovered to Blank. The tick
        // ran while still corrupted (20 points unstable, rate 3), so the
        // condition dropped to 47 and recovery did not restore it.
        assert_eq!(
            app.world().get::<UniquenessState>(entity),
            Some(&UniquenessState::Blank)
        );
        let condition = app
            .world()
            .get::<Equipment>(entity)
            .and_then(|equipment| equipment.items.first().map(|item| item.condition));
        assert_eq!(condition, Some(47));
    }
}
