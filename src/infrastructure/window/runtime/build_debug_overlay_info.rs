use super::AppRuntime;
use crate::domain::chunk::{CHUNK_DEPTH, CHUNK_WIDTH};
use crate::domain::player::CameraMode;
use crate::domain::ports::WorldAccess;
use crate::domain::raycast::RaycastHit;
use crate::infrastructure::renderer::DebugOverlayInfo;

impl AppRuntime {
    pub(super) fn build_debug_overlay_info(
        &self,
        block_hit: Option<RaycastHit>,
    ) -> DebugOverlayInfo {
        let pos = self.session.player.position;
        let eye = self.session.player.eye_position();
        let look = self.session.player.look_direction();

        let bx = pos.x.floor() as i32;
        let by = pos.y.floor() as i32;
        let bz = pos.z.floor() as i32;

        let eye_bx = eye.x.floor() as i32;
        let eye_by = eye.y.floor() as i32;
        let eye_bz = eye.z.floor() as i32;

        let cx = bx.div_euclid(CHUNK_WIDTH as i32);
        let cz = bz.div_euclid(CHUNK_DEPTH as i32);
        let lx = bx.rem_euclid(CHUNK_WIDTH as i32);
        let lz = bz.rem_euclid(CHUNK_DEPTH as i32);

        let facing = if look.x.abs() > look.z.abs() {
            if look.x > 0.0 {
                "Leste (+X)"
            } else {
                "Oeste (-X)"
            }
        } else if look.z > 0.0 {
            "Sul (+Z)"
        } else {
            "Norte (-Z)"
        };

        let feet_sky = self.world.get_sky_light(bx, by, bz);
        let eye_sky = self.world.get_sky_light(eye_bx, eye_by, eye_bz);
        let wt = &self.session.world_time;
        let global_sky = wt.sky_light_level();
        let effective_sky = ((eye_sky as f32) * (global_sky as f32 / 15.0)).round() as u8;

        let camera_label = match self.session.player.camera_mode {
            CameraMode::FirstPerson => "1a Pessoa",
            CameraMode::ThirdPerson => "3a Pessoa (Orbital)",
        };

        let left_lines = vec![
            "Rusty Stones (Pure Rust / OpenGL 3.3)".to_string(),
            format!(
                "{:.0} fps | Estado: {:?} | Camera: {}",
                self.current_fps, self.game_state, camera_label
            ),
            String::new(),
            format!("XYZ: {:.3} / {:.5} / {:.3}", pos.x, pos.y, pos.z),
            format!("Block: {} {} {}", bx, by, bz),
            format!("Chunk: {} {} in {} {}", lx, by, cx, cz),
            format!(
                "Facing: {} ({:.2}, {:.2}, {:.2})",
                facing, look.x, look.y, look.z
            ),
            String::new(),
            format!(
                "Local Light: {} sky (pes: {}, olhos: {})",
                effective_sky, feet_sky, eye_sky
            ),
            format!(
                "Global Sky: {}/15 (Sol: {:.0}%)",
                global_sky,
                wt.sun_intensity() * 100.0
            ),
            format!(
                "Tempo: Dia {} | {} ({}) [tick {}/24000]",
                wt.day_count(),
                wt.formatted_clock(),
                wt.period().as_str(),
                wt.day_ticks()
            ),
        ];

        let mob_count = self
            .ecs_world
            .storage::<crate::components::MobBrain>()
            .map_or(0, |s| s.len());
        let drop_count = self
            .ecs_world
            .storage::<crate::components::DropComponent>()
            .map_or(0, |s| s.len());

        let mut right_lines = vec![
            format!("Seed: {}", self.launch_config.seed),
            format!("Entidades: {} | Drops: {}", mob_count, drop_count),
            format!(
                "Vida: {:.1}/20 | Fome: {:.1}/20",
                self.session.player.health.current, self.session.player.hunger
            ),
            String::new(),
        ];

        if let Some(hit) = block_hit {
            let hpos = hit.block_pos;
            let block = self.world.get_block(hpos.x, hpos.y, hpos.z);
            let adj = hpos + hit.face_normal;
            let face_sky = self.world.get_sky_light(adj.x, adj.y, adj.z);
            right_lines.push(format!(
                "Targeted Block: {}, {}, {}",
                hpos.x, hpos.y, hpos.z
            ));
            right_lines.push(format!(
                "Block: {} (opacidade: {})",
                block.name(),
                block.light_opacity()
            ));
            right_lines.push(format!("Face Sky Light: {}/15", face_sky));
        } else {
            right_lines.push("Targeted Block: Nenhum".to_string());
        }

        DebugOverlayInfo {
            left_lines,
            right_lines,
        }
    }
}
