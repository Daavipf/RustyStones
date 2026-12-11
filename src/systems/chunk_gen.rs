use std::sync::Arc;

use crate::components::{Player, Transform};
use crate::ecs::World;
use crate::voxel::worldgen::pipeline::{
    ChunkSnapshot, NeighborWindow3x3, StageTask, MAX_DISPATCH_PER_FRAME, MAX_INTEGRATE_PER_FRAME,
};
use crate::voxel::{
    build_chunk_mesh, Chunk, ChunkCoord, ChunkStage, VoxelWorld, WorldGenPipeline, CHUNK_SIZE,
};

const VIEW_RADIUS: i32 = 4;
/// Cada estágio dependente de vizinhança 3x3 (Carved, Surfaced, Lit) exige +1 anel externo
/// para que todos os chunks dentro de `VIEW_RADIUS` atinjam `Ready` sem deadlock.
const GEN_RADIUS: i32 = VIEW_RADIUS + 3;

pub fn init_chunks_system(world: &mut World) {
    let seed = world.resource::<VoxelWorld>().seed;
    world
        .resource_mut::<WorldGenPipeline>()
        .reset_with_seed(seed);

    let mut coords = Vec::new();
    for cx in -GEN_RADIUS..=GEN_RADIUS {
        for cz in -GEN_RADIUS..=GEN_RADIUS {
            let coord = ChunkCoord { x: cx, z: cz };
            let chunk = Chunk::new(coord);
            let snapshot = Arc::new(ChunkSnapshot::from_chunk(&chunk));
            world
                .resource_mut::<VoxelWorld>()
                .chunk_data
                .insert(coord, chunk);

            world
                .resource_mut::<WorldGenPipeline>()
                .snapshots
                .insert(coord, snapshot);
            coords.push(coord);
        }
    }

    for coord in coords {
        let entity = world.spawn();
        world.insert_component(entity, coord);
        world
            .resource_mut::<VoxelWorld>()
            .chunks
            .insert(coord, entity);
    }

    // Avança os estágios iniciais com limite de segurança para evitar deadlock e manter o startup rápido.
    let mut safety_ticks = 0usize;
    while world
        .resource::<VoxelWorld>()
        .chunk_data
        .iter()
        .any(|(c, ch)| c.x.abs() <= VIEW_RADIUS && c.z.abs() <= VIEW_RADIUS && !ch.stage.is_ready())
    {
        step_chunk_pipeline(world, usize::MAX, usize::MAX);
        std::thread::sleep(std::time::Duration::from_millis(1));
        safety_ticks += 1;
        if safety_ticks > 5_000 {
            break;
        }
    }
}

/// Sistema executado a cada frame no `Stage::Update`:
/// 1. Garante presença de chunks ao redor do jogador.
/// 2. Integra resultados concluídos pelas worker threads.
/// 3. Despacha novos estágios cujos vizinhos 3x3 já atingiram o pré-requisito.
pub fn update_chunk_pipeline_system(world: &mut World) {
    ensure_chunks_around_player(world);
    step_chunk_pipeline(world, MAX_INTEGRATE_PER_FRAME, MAX_DISPATCH_PER_FRAME);
}

fn ensure_chunks_around_player(world: &mut World) {
    let center_coord = world
        .get_storage::<Player>()
        .and_then(|players| {
            let (pe, _) = players.iter().next()?;
            let t = world.get_storage::<Transform>()?.get(pe)?;
            Some(ChunkCoord {
                x: (t.position.x.floor() as i32).div_euclid(CHUNK_SIZE as i32),
                z: (t.position.z.floor() as i32).div_euclid(CHUNK_SIZE as i32),
            })
        })
        .unwrap_or(ChunkCoord { x: 0, z: 0 });

    let mut missing = Vec::new();
    {
        let vw = world.resource::<VoxelWorld>();
        for dx in -GEN_RADIUS..=GEN_RADIUS {
            for dz in -GEN_RADIUS..=GEN_RADIUS {
                let coord = ChunkCoord {
                    x: center_coord.x + dx,
                    z: center_coord.z + dz,
                };
                if !vw.chunk_data.contains_key(&coord) {
                    missing.push(coord);
                }
            }
        }
    }

    for coord in missing {
        let chunk = Chunk::new(coord);
        let snapshot = Arc::new(ChunkSnapshot::from_chunk(&chunk));
        world
            .resource_mut::<VoxelWorld>()
            .chunk_data
            .insert(coord, chunk);
        world
            .resource_mut::<WorldGenPipeline>()
            .snapshots
            .insert(coord, snapshot);

        let entity = world.spawn();
        world.insert_component(entity, coord);
        world
            .resource_mut::<VoxelWorld>()
            .chunks
            .insert(coord, entity);
    }
}

fn step_chunk_pipeline(world: &mut World, max_integrate: usize, max_dispatch: usize) {
    let current_seed = world.resource::<VoxelWorld>().seed;

    // 1. Recolhe resultados concluídos das worker threads
    let mut integrated = 0usize;
    while integrated < max_integrate {
        let res = world.resource::<WorldGenPipeline>().try_recv_result();
        let Some(res) = res else {
            break;
        };
        if res.seed != current_seed {
            continue;
        }

        let updated_snapshot = {
            let vw = world.resource_mut::<VoxelWorld>();
            if let Some(chunk) = vw.chunk_data.get_mut(&res.coord) {
                chunk.blocks = res.blocks;
                chunk.skylight = res.skylight;
                chunk.stage = res.completed_stage;
                chunk.in_flight = false;
                if chunk.stage == ChunkStage::Lit {
                    chunk.stage = ChunkStage::Ready;
                    chunk.dirty = true;
                }
                Some(Arc::new(ChunkSnapshot::from_chunk(chunk)))
            } else {
                None
            }
        };

        if let Some(snap) = updated_snapshot {
            world
                .resource_mut::<WorldGenPipeline>()
                .snapshots
                .insert(res.coord, snap);
        }
        integrated += 1;
    }

    // 2. Avalia candidatos elegíveis para avançar de estágio respeitando vizinhança 3x3
    let mut candidates: Vec<(ChunkCoord, ChunkStage)> = Vec::new();
    {
        let vw = world.resource::<VoxelWorld>();
        for (&coord, chunk) in &vw.chunk_data {
            if chunk.in_flight || chunk.stage.is_ready() {
                continue;
            }
            let Some(next_stage) = chunk.stage.next() else {
                continue;
            };
            if next_stage == ChunkStage::Ready {
                continue;
            }

            // BaseTerrain depende apenas do próprio chunk; estágios seguintes exigem 3x3 no estágio anterior
            let deps_met = if next_stage == ChunkStage::BaseTerrain {
                true
            } else {
                let req_stage = chunk.stage;
                let mut ok = true;
                'outer: for dx in -1..=1 {
                    for dz in -1..=1 {
                        let n_coord = ChunkCoord {
                            x: coord.x + dx,
                            z: coord.z + dz,
                        };
                        let Some(n_chunk) = vw.chunk_data.get(&n_coord) else {
                            ok = false;
                            break 'outer;
                        };
                        if !n_chunk.stage.is_at_least(req_stage) {
                            ok = false;
                            break 'outer;
                        }
                    }
                }
                ok
            };

            if deps_met {
                candidates.push((coord, next_stage));
            }
        }
    }

    // Ordena deterministicamente para priorizar chunks próximos da origem
    candidates.sort_by_key(|(c, _)| c.x * c.x + c.z * c.z);

    let mut dispatched = 0usize;
    for (coord, target_stage) in candidates {
        if dispatched >= max_dispatch {
            break;
        }

        let mut win = [[None, None, None], [None, None, None], [None, None, None]];
        {
            let pipeline = world.resource::<WorldGenPipeline>();
            for dx in -1..=1 {
                for dz in -1..=1 {
                    let n_coord = ChunkCoord {
                        x: coord.x + dx,
                        z: coord.z + dz,
                    };
                    win[(dx + 1) as usize][(dz + 1) as usize] =
                        pipeline.snapshots.get(&n_coord).cloned();
                }
            }
        }

        let task = StageTask {
            seed: current_seed,
            coord,
            target_stage,
            neighbors: NeighborWindow3x3 { chunks: win },
        };

        if world.resource::<WorldGenPipeline>().try_dispatch(task) {
            if let Some(chunk) = world
                .resource_mut::<VoxelWorld>()
                .chunk_data
                .get_mut(&coord)
            {
                chunk.in_flight = true;
            }
            dispatched += 1;
        }
    }
}

pub fn rebuild_dirty_chunks_system(world: &mut World) {
    let dirty_coords: Vec<ChunkCoord> = world
        .resource::<VoxelWorld>()
        .chunk_data
        .iter()
        .filter_map(|(&coord, chunk)| {
            if chunk.dirty && chunk.stage.is_ready() {
                Some(coord)
            } else {
                None
            }
        })
        .collect();

    if dirty_coords.is_empty() {
        return;
    }

    let mut built = Vec::with_capacity(dirty_coords.len());
    {
        let voxel_world = world.resource::<VoxelWorld>();
        for &coord in &dirty_coords {
            let chunk = &voxel_world.chunk_data[&coord];
            let entity = voxel_world.chunks[&coord];
            let mesh = build_chunk_mesh(chunk, voxel_world);
            built.push((coord, entity, mesh));
        }
    }

    for (coord, entity, mesh) in built {
        world.insert_component(entity, mesh);
        if let Some(chunk) = world
            .resource_mut::<VoxelWorld>()
            .chunk_data
            .get_mut(&coord)
        {
            chunk.dirty = false;
        }
    }
}
