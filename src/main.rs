mod application;
pub mod components;
mod domain;
pub mod ecs;
mod infrastructure;
pub mod systems;

fn main() {
    infrastructure::window::run();
}
