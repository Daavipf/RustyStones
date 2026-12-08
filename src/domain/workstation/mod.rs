mod grid_crafting;

pub use grid_crafting::{CraftingGridState, GridCraftingStation};

/// Identificador leve de estação de trabalho.
/// Usado em `BlockInteraction::OpenWorkstation(WorkstationKind)` e como filtro de receitas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WorkstationKind {
    PlayerInventory2x2,
    CraftingTable3x3,
}

impl WorkstationKind {
    /// Retorna a especificação declarativa canônica associada ao tipo de estação.
    #[inline]
    pub const fn spec(self) -> WorkstationSpec {
        match self {
            WorkstationKind::PlayerInventory2x2 => GridCraftingStation::player_inventory().spec(),
            WorkstationKind::CraftingTable3x3 => GridCraftingStation::crafting_table().spec(),
        }
    }

    /// Fabrica o estado de runtime inicial para a estação solicitada.
    pub fn create_state(self) -> ActiveWorkstationState {
        match self {
            WorkstationKind::PlayerInventory2x2 | WorkstationKind::CraftingTable3x3 => {
                ActiveWorkstationState::CraftingGrid(CraftingGridState::from_spec(self.spec()))
            }
        }
    }
}

/// Metadados declarativos consumidos pela UI e pelo motor de receitas sem acoplamento a tipos concretos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkstationSpec {
    pub kind: WorkstationKind,
    pub title: &'static str,
    pub input_dims: (usize, usize), // (2, 2) no inventário; (3, 3) na Crafting Table
    pub has_output_slot: bool,
}

/// Contrato (Strategy / Factory) para comportamentos de estações de trabalho.
pub trait WorkstationBehavior {
    fn spec(&self) -> WorkstationSpec;

    fn instantiate(&self) -> ActiveWorkstationState {
        ActiveWorkstationState::CraftingGrid(CraftingGridState::from_spec(self.spec()))
    }
}

/// Estado ativo da estação aberta pelo jogador (State Pattern).
/// Futuras estações (ex.: `Furnace(FurnaceState)`) adicionam variantes próprias aqui
/// sem quebrar estações baseadas em grade.
#[derive(Debug, Clone)]
pub enum ActiveWorkstationState {
    CraftingGrid(CraftingGridState),
}

impl ActiveWorkstationState {
    #[inline]
    pub const fn kind(&self) -> WorkstationKind {
        match self {
            ActiveWorkstationState::CraftingGrid(grid) => grid.kind,
        }
    }

    #[inline]
    pub const fn spec(&self) -> WorkstationSpec {
        self.kind().spec()
    }

    #[inline]
    pub fn as_grid(&self) -> Option<&CraftingGridState> {
        match self {
            ActiveWorkstationState::CraftingGrid(grid) => Some(grid),
        }
    }

    #[inline]
    pub fn as_grid_mut(&mut self) -> Option<&mut CraftingGridState> {
        match self {
            ActiveWorkstationState::CraftingGrid(grid) => Some(grid),
        }
    }
}
