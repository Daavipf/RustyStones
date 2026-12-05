use super::super::events::EventBus;
use super::super::health::DamageSource;
use super::super::pathfinding::{find_voxel_path, is_walkable_stand};
use super::super::player::Player;
use super::super::ports::WorldAccess;
use super::{Entity, MobState, PATH_RECALC_INTERVAL};
use glam::{IVec3, Vec3};

const ASTAR_MAX_NODES: usize = 64;

impl Entity {
    pub(super) fn step_ai(
        &mut self,
        dt: f32,
        player_pos: Vec3,
        dist_to_player: f32,
        world: &impl WorldAccess,
        world_time: &super::super::world_time::WorldTime,
    ) -> (Vec3, f32) {
        // Transições de Estado (State Pattern)
        if self.kind.is_hostile() {
            let local_sky = world.get_sky_light(
                self.position.x.floor() as i32,
                (self.position.y + 1.0).floor() as i32,
                self.position.z.floor() as i32,
            );
            let effective_light =
                ((local_sky as f32) * (world_time.sky_light_level() as f32 / 15.0)).round() as u8;

            // Agressivo a 16 blocos no escuro/noite; alcance curto (4.5 blocos) sob luz plena
            let aggro_range = if effective_light <= 7 { 16.0 } else { 4.5 };

            if dist_to_player <= aggro_range {
                self.state = MobState::Chase;
            } else if dist_to_player > aggro_range + 6.0
                && !matches!(self.state, MobState::Idle { .. })
            {
                self.state = MobState::Idle { timer: 2.0 };
                self.path.clear();
            }
        } else {
            match self.state {
                MobState::Idle { mut timer } => {
                    timer -= dt;
                    if timer <= 0.0 {
                        // Escolhe ponto aleatório num raio de 8 blocos
                        let angle = self.next_rand_f32() * std::f32::consts::TAU;
                        let radius = 3.0 + self.next_rand_f32() * 5.0;
                        let tx = (self.position.x + angle.cos() * radius).floor() as i32;
                        let tz = (self.position.z + angle.sin() * radius).floor() as i32;

                        let mut found_target = None;
                        for dy in -3..=3 {
                            let cand = IVec3::new(tx, self.position.y.floor() as i32 + dy, tz);
                            if is_walkable_stand(cand, world) {
                                found_target = Some(Vec3::new(
                                    cand.x as f32 + 0.5,
                                    cand.y as f32,
                                    cand.z as f32 + 0.5,
                                ));
                                break;
                            }
                        }

                        if let Some(target) = found_target {
                            let wander_time = 3.0 + self.next_rand_f32() * 2.0;
                            self.state = MobState::Wander {
                                target,
                                timer: wander_time,
                            };
                            self.path_timer = 0.0; // Força cálculo inicial imediato
                        } else {
                            self.state = MobState::Idle {
                                timer: 2.0 + self.next_rand_f32() * 2.0,
                            };
                        }
                    } else {
                        self.state = MobState::Idle { timer };
                    }
                }
                MobState::Wander { target, mut timer } => {
                    timer -= dt;
                    let horiz_dist =
                        Vec3::new(target.x - self.position.x, 0.0, target.z - self.position.z)
                            .length();
                    if timer <= 0.0 || horiz_dist < 0.6 {
                        self.state = MobState::Idle {
                            timer: 3.0 + self.next_rand_f32() * 2.0,
                        };
                        self.path.clear();
                    } else {
                        self.state = MobState::Wander { target, timer };
                    }
                }
                MobState::Flee {
                    away_dir,
                    mut timer,
                } => {
                    timer -= dt;
                    if timer <= 0.0 {
                        self.state = MobState::Idle { timer: 2.0 };
                    } else {
                        self.state = MobState::Flee { away_dir, timer };
                    }
                }
                MobState::Chase => {}
            }
        }

        // Navegação (A* a 4 Hz + Steering direto nos intervalos)
        match self.state {
            MobState::Idle { .. } => (Vec3::ZERO, 0.0),
            MobState::Flee { away_dir, .. } => (away_dir, 1.55),
            MobState::Wander { target, .. } => {
                self.update_path_to(dt, target, world);
                (self.steering_direction(target), 0.75)
            }
            MobState::Chase => {
                self.update_path_to(dt, player_pos, world);
                (self.steering_direction(player_pos), 1.0)
            }
        }
    }

    pub(super) fn update_path_to(&mut self, dt: f32, target: Vec3, world: &impl WorldAccess) {
        self.path_timer -= dt;
        if self.path_timer <= 0.0 {
            self.path_timer = PATH_RECALC_INTERVAL;
            let start = IVec3::new(
                self.position.x.floor() as i32,
                (self.position.y + 0.1).floor() as i32,
                self.position.z.floor() as i32,
            );
            let goal = IVec3::new(
                target.x.floor() as i32,
                (target.y + 0.1).floor() as i32,
                target.z.floor() as i32,
            );
            self.path = find_voxel_path(start, goal, ASTAR_MAX_NODES, world);
        }
    }

    pub(super) fn steering_direction(&mut self, fallback_target: Vec3) -> Vec3 {
        while let Some(&next_node) = self.path.first() {
            let wp = Vec3::new(
                next_node.x as f32 + 0.5,
                next_node.y as f32,
                next_node.z as f32 + 0.5,
            );
            let d = Vec3::new(wp.x - self.position.x, 0.0, wp.z - self.position.z).length();
            if d < 0.45 {
                self.path.remove(0);
            } else {
                break;
            }
        }

        let target_pt = if let Some(&next_node) = self.path.first() {
            Vec3::new(
                next_node.x as f32 + 0.5,
                next_node.y as f32,
                next_node.z as f32 + 0.5,
            )
        } else {
            fallback_target
        };

        let mut dir = Vec3::new(
            target_pt.x - self.position.x,
            0.0,
            target_pt.z - self.position.z,
        );
        if dir.length_squared() > 1e-4 {
            dir = dir.normalize();
        }
        dir
    }

    pub(super) fn try_melee_attack(
        &mut self,
        player: &mut Player,
        to_player: Vec3,
        dist_to_player: f32,
        events: &mut EventBus,
    ) {
        if self.kind.is_hostile() && dist_to_player < 1.35 && self.attack_cooldown <= 0.0 {
            if player.apply_damage(3.0, DamageSource::EntityAttack, events) {
                self.attack_cooldown = 1.0;
                let mut kb = Vec3::new(to_player.x, 0.0, to_player.z);
                if kb.length_squared() > 1e-4 {
                    kb = kb.normalize();
                    player.velocity.x += kb.x * 4.5;
                    player.velocity.z += kb.z * 4.5;
                }
            }
        }
    }
}
