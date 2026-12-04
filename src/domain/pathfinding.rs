use super::ports::WorldAccess;
use glam::IVec3;
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

#[derive(Clone, Copy, PartialEq, Eq)]
struct Node {
    pos: IVec3,
    f_score: i32,
}

impl Ord for Node {
    fn cmp(&self, other: &Self) -> Ordering {
        other.f_score.cmp(&self.f_score)
    }
}

impl PartialOrd for Node {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[inline]
fn heuristic(a: IVec3, b: IVec3) -> i32 {
    (a.x - b.x).abs() + (a.y - b.y).abs() + (a.z - b.z).abs()
}

/// Verifica se uma entidade de ~2 blocos de altura cabe com os pés em `feet`
#[inline]
pub fn is_walkable_stand(feet: IVec3, world: &impl WorldAccess) -> bool {
    let below = world.get_block(feet.x, feet.y - 1, feet.z);
    if !below.is_solid() || below.properties().contact_damage > 0.0 {
        return false;
    }
    let body0 = world.get_block(feet.x, feet.y, feet.z);
    let body1 = world.get_block(feet.x, feet.y + 1, feet.z);
    !body0.is_solid() && !body1.is_solid()
}

/// A* em grade 3D limitado a `max_nodes` (64 nós) com suporte a degraus de 1 bloco e quedas de até 3 blocos.
pub fn find_voxel_path(
    start: IVec3,
    goal: IVec3,
    max_nodes: usize,
    world: &impl WorldAccess,
) -> Vec<IVec3> {
    if start == goal {
        return Vec::new();
    }

    let mut open = BinaryHeap::new();
    let mut came_from: HashMap<IVec3, IVec3> = HashMap::with_capacity(max_nodes);
    let mut g_score: HashMap<IVec3, i32> = HashMap::with_capacity(max_nodes);

    g_score.insert(start, 0);
    open.push(Node {
        pos: start,
        f_score: heuristic(start, goal),
    });

    let mut best_node = start;
    let mut best_h = heuristic(start, goal);
    let mut expanded = 0usize;

    const DIRS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

    while let Some(current) = open.pop() {
        if current.pos == goal || expanded >= max_nodes {
            if current.pos == goal {
                best_node = goal;
            }
            break;
        }
        expanded += 1;

        let cur_g = *g_score.get(&current.pos).unwrap_or(&i32::MAX);

        for (dx, dz) in DIRS {
            let nx = current.pos.x + dx;
            let nz = current.pos.z + dz;

            // Candidatos verticais: mesmo nível (0), subir degrau (+1), descer (-1, -2, -3)
            let mut next_pos = None;
            for dy in [0, 1, -1, -2, -3] {
                let candidate = IVec3::new(nx, current.pos.y + dy, nz);
                if dy == 1 {
                    // Exige espaço livre acima da cabeça antes de pular o degrau
                    if world
                        .get_block(current.pos.x, current.pos.y + 2, current.pos.z)
                        .is_solid()
                    {
                        continue;
                    }
                }
                if is_walkable_stand(candidate, world) {
                    next_pos = Some(candidate);
                    break;
                }
            }

            if let Some(neighbor) = next_pos {
                let step_cost = if neighbor.y > current.pos.y { 2 } else { 1 };
                let tentative_g = cur_g + step_cost;

                if tentative_g < *g_score.get(&neighbor).unwrap_or(&i32::MAX) {
                    came_from.insert(neighbor, current.pos);
                    g_score.insert(neighbor, tentative_g);
                    let h = heuristic(neighbor, goal);
                    if h < best_h {
                        best_h = h;
                        best_node = neighbor;
                    }
                    open.push(Node {
                        pos: neighbor,
                        f_score: tentative_g + h,
                    });
                }
            }
        }
    }

    // Reconstrói o caminho até o destino (ou até o nó mais próximo alcançado dentro do orçamento de 64 nós)
    let mut path = Vec::new();
    let mut curr = best_node;
    while curr != start {
        path.push(curr);
        if let Some(&prev) = came_from.get(&curr) {
            curr = prev;
        } else {
            break;
        }
    }
    path.reverse();
    path
}
