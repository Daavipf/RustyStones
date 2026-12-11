use crate::components::{
    Collider, FallTracker, Health, Hunger, Player, RiggedPose, Transform, Velocity,
};
use crate::ecs::{Entity, World};
use crate::math::Vec3;
use crate::platform::Time;
use crate::voxel::{VoxelWorld, CHUNK_HEIGHT};

/// Atualiza vida, fome, exaustão, regeneração, dano de queda e respawn do jogador.
pub fn vitals_system(world: &mut World) {
    let dt = world.resource::<Time>().delta;

    let player_entities: Vec<Entity> = world
        .get_storage::<Player>()
        .map(|s| s.iter().map(|(e, _)| e).collect())
        .unwrap_or_default();

    for entity in player_entities {
        let mut health = *world.get_storage::<Health>().unwrap().get(entity).unwrap();
        let mut hunger = *world.get_storage::<Hunger>().unwrap().get(entity).unwrap();
        let mut fall = *world
            .get_storage::<FallTracker>()
            .unwrap()
            .get(entity)
            .unwrap();

        let (pos, vel, col) = {
            let t = world
                .get_storage::<Transform>()
                .unwrap()
                .get(entity)
                .unwrap();
            let v = world
                .get_storage::<Velocity>()
                .unwrap()
                .get(entity)
                .unwrap();
            let c = world
                .get_storage::<Collider>()
                .unwrap()
                .get(entity)
                .unwrap();
            (t.position, v.linear, *c)
        };

        health.tick(dt);

        // 1. Dano de queda ao aterrissar após queda superior a 3.5 blocos
        if !col.on_ground {
            if !fall.was_airborne {
                fall.was_airborne = true;
                fall.peak_y = pos.y;
            } else if pos.y > fall.peak_y {
                fall.peak_y = pos.y;
            }
        } else if fall.was_airborne {
            let fall_dist = fall.peak_y - pos.y;
            if fall_dist > 3.5 {
                let dmg = (fall_dist - 3.0).floor();
                if dmg > 0.0 {
                    health.apply_damage(dmg);
                }
            }
            fall.was_airborne = false;
            fall.peak_y = pos.y;
        }

        // 2. Exaustão metabólica por deslocamento
        let horiz_speed = (vel.x * vel.x + vel.z * vel.z).sqrt();
        if horiz_speed > 0.2 {
            let rate = if horiz_speed > 4.8 { 0.14 } else { 0.04 };
            hunger.add_exhaustion(rate * horiz_speed * dt);
        }

        // 3. Regeneração natural quando bem alimentado ou inanição quando fome = 0
        if hunger.food >= 18.0 && health.current < health.max {
            hunger.regen_timer += dt;
            if hunger.regen_timer >= 3.0 {
                hunger.regen_timer = 0.0;
                health.heal(1.0);
                hunger.add_exhaustion(1.5);
            }
        } else if hunger.food <= 0.0 {
            hunger.starve_timer += dt;
            if hunger.starve_timer >= 4.0 {
                hunger.starve_timer = 0.0;
                if health.current > 1.0 {
                    health.apply_damage(1.0);
                }
            }
        } else {
            hunger.regen_timer = 0.0;
            hunger.starve_timer = 0.0;
        }

        // 4. Respawn automático caso a vida chegue a 0
        if health.is_dead() {
            let spawn_x = 8.0;
            let spawn_z = 8.0;
            let mut spawn_y = 32.0;
            {
                let vw = world.resource::<VoxelWorld>();
                for y in (0..CHUNK_HEIGHT as i32).rev() {
                    if vw.get_block(spawn_x as i32, y, spawn_z as i32).is_solid() {
                        spawn_y = (y + 1) as f32;
                        break;
                    }
                }
            }
            health.current = health.max;
            health.invuln_timer = 1.5;
            hunger = Hunger::default();
            fall = FallTracker::default();

            if let Some(t) = world
                .get_storage_mut::<Transform>()
                .unwrap()
                .get_mut(entity)
            {
                t.position = Vec3::new(spawn_x, spawn_y, spawn_z);
            }
            if let Some(v) = world.get_storage_mut::<Velocity>().unwrap().get_mut(entity) {
                v.linear = Vec3::default();
            }
        }

        *world
            .get_storage_mut::<Health>()
            .unwrap()
            .get_mut(entity)
            .unwrap() = health;
        *world
            .get_storage_mut::<Hunger>()
            .unwrap()
            .get_mut(entity)
            .unwrap() = hunger;
        *world
            .get_storage_mut::<FallTracker>()
            .unwrap()
            .get_mut(entity)
            .unwrap() = fall;

        if let Some(pose) = world
            .get_storage_mut::<RiggedPose>()
            .and_then(|s| s.get_mut(entity))
        {
            pose.update(dt, horiz_speed, false);
        }
    }
}
