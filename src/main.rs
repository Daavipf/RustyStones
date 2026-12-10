mod application;
pub mod components;
mod domain;
pub mod ecs;
mod infrastructure;

fn main() {
    infrastructure::window::run();
}
