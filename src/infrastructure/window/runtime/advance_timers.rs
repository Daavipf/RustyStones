use std::time::Instant;

use super::AppRuntime;

impl AppRuntime {
    pub(super) fn advance_timers(&mut self) -> f32 {
        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().min(0.05);
        self.last_frame = now;
        self.frame_count += 1;

        let elapsed = now.duration_since(self.fps_timer).as_secs_f32();
        if elapsed >= 0.5 {
            self.current_fps = self.frame_count as f32 / elapsed;
            let wt = &self.session.world_time;
            self.hud_text = format!("{} ({})", wt.formatted_clock(), wt.period().as_str());
            self.frame_count = 0;
            self.fps_timer = now;
        }

        dt
    }
}
