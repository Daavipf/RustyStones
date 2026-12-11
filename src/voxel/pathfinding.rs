use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

use crate::math::Vec3;

use super::chunk::CHUNK_HEIGHT;
use super::world::VoxelWorld;

const MAX_ASTAR_NODES: usize = 320;
const MAX_DROP_HEIGHT: i32 = 3;

#[derive(Copy, Clone, Eq, PartialEq)]
struct OpenNode {
    pos: [i32; 3],
    f_cost: i32,
    g_cost: i32,
}

impl Ord for OpenNode {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .f_cost
            .cmp(&self.f_cost)
            .then_with(|| other.g_cost.cmp(&self.g_cost))
    }
}

impl PartialOrd for OpenNode {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Verifica se uma entidade com altura `entity_height` (em blocos inteiros) pode ficar em pé em `(x, y, z)`.
#[inline]
pub fn is_walkable_cell(vw: &VoxelWorld, x: i32, y: i32, z: i32, entity_height: i32) -> bool {
    if y <= 0 || y + entity_height >= CHUNK_HEIGHT as i32 {
        return false;
    }
    if !vw.get_block(x, y - 1, z).is_solid() {
        return false;
    }
    for dy in 0..entity_height {
        if vw.get_block(x, y + dy, z).is_solid() {
            return false;
        }
    }
    true
}

/// Encontra a altura caminhável mais próxima na coluna `(x, z)` ao redor de `ref_y`.
pub fn snap_to_walkable_y(
    vw: &VoxelWorld,
    x: i32,
    ref_y: i32,
    z: i32,
    entity_height: i32,
) -> Option<i32> {
    for delta in 0..=4 {
        for &dy in &[delta, -delta] {
            let cy = ref_y + dy;
            if is_walkable_cell(vw, x, cy, z, entity_height) {
                return Some(cy);
            }
        }
    }
    None
}

/// Pathfinding A* 3D em grid voxel com suporte a degrau (+1 Y) e queda segura (até -3 Y).
pub fn find_voxel_path(
    vw: &VoxelWorld,
    start_world: Vec3,
    goal_world: Vec3,
    entity_height: i32,
) -> Vec<Vec3> {
    let sx = start_world.x.floor() as i32;
    let sy = start_world.y.round() as i32;
    let sz = start_world.z.floor() as i32;

    let gx = goal_world.x.floor() as i32;
    let gy = goal_world.y.round() as i32;
    let gz = goal_world.z.floor() as i32;

    let Some(start_y) = snap_to_walkable_y(vw, sx, sy, sz, entity_height) else {
        return Vec::new();
    };
    let Some(goal_y) = snap_to_walkable_y(vw, gx, gy, gz, entity_height) else {
        return Vec::new();
    };

    let start = [sx, start_y, sz];
    let goal = [gx, goal_y, gz];
    if start == goal {
        return vec![Vec3::new(
            goal[0] as f32 + 0.5,
            goal[1] as f32,
            goal[2] as f32 + 0.5,
        )];
    }

    let mut open = BinaryHeap::new();
    let mut g_scores: HashMap<[i32; 3], i32> = HashMap::new();
    let mut came_from: HashMap<[i32; 3], [i32; 3]> = HashMap::new();

    g_scores.insert(start, 0);
    open.push(OpenNode {
        pos: start,
        f_cost: heuristic(start, goal),
        g_cost: 0,
    });

    let mut best_node = start;
    let mut best_h = heuristic(start, goal);
    let mut expanded = 0usize;

    const DIRS: [(i32, i32, i32); 8] = [
        (1, 0, 10),
        (-1, 0, 10),
        (0, 1, 10),
        (0, -1, 10),
        (1, 1, 14),
        (1, -1, 14),
        (-1, 1, 14),
        (-1, -1, 14),
    ];

    while let Some(current) = open.pop() {
        if current.pos == goal {
            best_node = goal;
            break;
        }

        expanded += 1;
        if expanded >= MAX_ASTAR_NODES {
            break;
        }

        let cur_g = *g_scores.get(&current.pos).unwrap_or(&i32::MAX);
        if current.g_cost > cur_g {
            continue;
        }

        let [cx, cy, cz] = current.pos;

        for (dx, dz, step_cost) in DIRS {
            let nx = cx + dx;
            let nz = cz + dz;

            // Evita cortar quinas sólidas na diagonal
            if dx != 0 && dz != 0 {
                if vw.get_block(cx + dx, cy, cz).is_solid()
                    || vw.get_block(cx, cy, cz + dz).is_solid()
                {
                    continue;
                }
            }

            // 1. Mesmo nível, subida de 1 bloco ou descida de até MAX_DROP_HEIGHT blocos
            let mut next_y = None;
            if is_walkable_cell(vw, nx, cy, nz, entity_height) {
                next_y = Some(cy);
            } else if !vw.get_block(cx, cy + entity_height, cz).is_solid()
                && is_walkable_cell(vw, nx, cy + 1, nz, entity_height)
            {
                next_y = Some(cy + 1);
            } else {
                for drop in 1..=MAX_DROP_HEIGHT {
                    let dy = cy - drop;
                    if is_walkable_cell(vw, nx, dy, nz, entity_height) {
                        next_y = Some(dy);
                        break;
                    }
                }
            }

            let Some(ny) = next_y else {
                continue;
            };

            let neighbor = [nx, ny, nz];
            let vertical_penalty = (ny - cy).abs() * 4;
            let tentative_g = cur_g + step_cost + vertical_penalty;

            if tentative_g < *g_scores.get(&neighbor).unwrap_or(&i32::MAX) {
                came_from.insert(neighbor, current.pos);
                g_scores.insert(neighbor, tentative_g);
                let h = heuristic(neighbor, goal);
                if h < best_h {
                    best_h = h;
                    best_node = neighbor;
                }
                open.push(OpenNode {
                    pos: neighbor,
                    f_cost: tentative_g + h,
                    g_cost: tentative_g,
                });
            }
        }
    }

    let mut rev_path = Vec::new();
    let mut curr = best_node;
    rev_path.push(curr);
    while let Some(&prev) = came_from.get(&curr) {
        rev_path.push(prev);
        curr = prev;
    }
    rev_path.reverse();

    // Ignora o nó de origem se houver passos seguintes
    let start_slice = if rev_path.len() > 1 { 1 } else { 0 };
    rev_path[start_slice..]
        .iter()
        .map(|p| Vec3::new(p[0] as f32 + 0.5, p[1] as f32, p[2] as f32 + 0.5))
        .collect()
}

#[inline]
fn heuristic(a: [i32; 3], b: [i32; 3]) -> i32 {
    let dx = (a[0] - b[0]).abs();
    let dy = (a[1] - b[1]).abs();
    let dz = (a[2] - b[2]).abs();
    (dx + dz) * 10 + dy * 12
}
