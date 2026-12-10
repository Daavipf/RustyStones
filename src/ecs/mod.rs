// src/ecs/mod.rs

pub mod commands;
pub mod entity;
pub mod schedule;
pub mod storage;
pub mod world;

pub use commands::{spawn_drop_entity, spawn_mob_entity, DespawnQueue, MobSpawnerState};
pub use entity::{EntityAllocator, EntityId};
pub use schedule::{Schedule, Stage, SystemFn};
pub use storage::SparseSet;
pub use world::World;

/// Recurso global que armazena o delta time (em segundos) do frame atual.
#[derive(Debug, Clone, Copy, Default)]
pub struct FrameDelta(pub f32);

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq)]
    struct Pos(f32, f32);

    #[derive(Debug, Clone, Copy, PartialEq)]
    struct DeltaTime(f32);

    #[test]
    fn entity_lifecycle_and_generational_safety() {
        let mut world = World::new();
        let e1 = world.spawn();
        world.insert(e1, Pos(1.0, 2.0));

        assert!(world.is_alive(e1));
        assert_eq!(world.get::<Pos>(e1), Some(&Pos(1.0, 2.0)));

        assert!(world.despawn(e1));
        assert!(!world.is_alive(e1));
        assert_eq!(world.get::<Pos>(e1), None);

        // Índice reciclado com nova geração não deve acessar dados antigos
        let e2 = world.spawn();
        assert_eq!(e1.index, e2.index);
        assert_ne!(e1.generation, e2.generation);
        assert_eq!(world.get::<Pos>(e2), None);
    }

    #[test]
    fn schedule_executes_systems_with_resources() {
        fn move_system(world: &mut World) {
            let dt = world.expect_resource::<DeltaTime>().0;
            if let Some(positions) = world.storage_mut::<Pos>() {
                for (_, pos) in positions.iter_mut() {
                    pos.0 += 10.0 * dt;
                }
            }
        }

        let mut world = World::new();
        world.insert_resource(DeltaTime(0.5));
        let e = world.spawn();
        world.insert(e, Pos(0.0, 0.0));

        let mut schedule = Schedule::new();
        schedule.add_system(Stage::Physics, move_system);
        schedule.run(&mut world);

        assert_eq!(world.get::<Pos>(e), Some(&Pos(5.0, 0.0)));
    }
}
