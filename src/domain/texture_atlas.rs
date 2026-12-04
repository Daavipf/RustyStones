use super::block::BlockId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlockFace {
    Top,
    Bottom,
    North,
    South,
    West,
    East,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct UvRect {
    pub u_min: f32,
    pub v_min: f32,
    pub u_max: f32,
    pub v_max: f32,
}

/// Contrato (Port) para consulta de coordenadas UV no Texture Atlas.
pub trait TextureUvProvider {
    fn get_uv(&self, block: BlockId, face: BlockFace) -> UvRect;
}
