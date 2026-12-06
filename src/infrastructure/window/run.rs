use super::AppRuntime;

/// Ponto de entrada público acionado por `main.rs`.
pub fn run() {
    let mut runtime = AppRuntime::initialize();
    runtime.run();
}
