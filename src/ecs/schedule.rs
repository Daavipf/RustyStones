// src/ecs/schedule.rs

use super::world::World;

pub type SystemFn = fn(&mut World);

/// Fases explícitas de execução a cada tick/frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Stage {
    Input = 0,
    Ai = 1,
    Action = 2,
    Physics = 3,
    CombatAndSurvival = 4,
    WorldStreaming = 5,
    RenderExtract = 6,
}

#[derive(Default)]
pub struct Schedule {
    stages: [Vec<SystemFn>; 7],
}

impl Schedule {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_system(&mut self, stage: Stage, system: SystemFn) -> &mut Self {
        self.stages[stage as usize].push(system);
        self
    }

    pub fn run(&self, world: &mut World) {
        for stage_systems in &self.stages {
            for system in stage_systems {
                system(world);
            }
        }
    }
}
