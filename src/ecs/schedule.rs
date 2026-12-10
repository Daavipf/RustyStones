use super::world::World;

pub type SystemFn = fn(&mut World);

#[derive(Copy, Clone, Eq, PartialEq, Hash)]
pub enum Stage {
    Startup,
    Input,
    Update,
    Render,
}

#[derive(Default)]
pub struct Schedule {
    startup: Vec<SystemFn>,
    input: Vec<SystemFn>,
    update: Vec<SystemFn>,
    render: Vec<SystemFn>,
}

impl Schedule {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_system(&mut self, stage: Stage, sys: SystemFn) {
        match stage {
            Stage::Startup => self.startup.push(sys),
            Stage::Input => self.input.push(sys),
            Stage::Update => self.update.push(sys),
            Stage::Render => self.render.push(sys),
        }
    }

    pub fn run_stage(&self, stage: Stage, world: &mut World) {
        let systems = match stage {
            Stage::Startup => &self.startup,
            Stage::Input => &self.input,
            Stage::Update => &self.update,
            Stage::Render => &self.render,
        };
        for sys in systems {
            sys(world);
        }
    }
}
