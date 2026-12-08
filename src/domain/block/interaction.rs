pub use crate::domain::workstation::WorkstationKind;

/// Define o comportamento ao pressionar o botão de ação secundária (clique direito)
/// mirando diretamente em um bloco do mundo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlockInteraction {
    None,
    /// Abre uma estação de crafting (ponto de extensão para Crafting Table, Fornalha, etc.)
    OpenWorkstation(WorkstationKind),
}
