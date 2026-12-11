use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::voxel::block::BlockId;
use crate::voxel::chunk::{Chunk, ChunkCoord, ChunkStage, CHUNK_HEIGHT, CHUNK_SIZE, CHUNK_VOLUME};
use crate::voxel::lighting::MAX_SKYLIGHT;
use crate::voxel::worldgen::noise::{fbm_2d, fbm_3d};
use crate::voxel::worldgen::pool::{PooledChunkData, ResourcePool};
use crate::voxel::worldgen::terrain::{evaluate_base_density, sample_terrain_column};
use crate::voxel::worldgen::WorldGenContext;

/// Dimensões da grade subamostrada de densidade 3D (células de 4x8x4 voxels).
pub const DENSITY_CELL_X: usize = 4;
pub const DENSITY_CELL_Y: usize = 8;
pub const DENSITY_CELL_Z: usize = 4;

pub const DENSITY_GRID_X: usize = (CHUNK_SIZE / DENSITY_CELL_X) + 1; // 5
pub const DENSITY_GRID_Y: usize = (CHUNK_HEIGHT / DENSITY_CELL_Y) + 1; // 9
pub const DENSITY_GRID_Z: usize = (CHUNK_SIZE / DENSITY_CELL_Z) + 1; // 5
pub const DENSITY_GRID_LEN: usize = DENSITY_GRID_X * DENSITY_GRID_Y * DENSITY_GRID_Z; // 225

/// Máximo de tarefas despachadas por frame para manter orçamento < 16.6 ms.
pub const MAX_DISPATCH_PER_FRAME: usize = 8;
/// Máximo de resultados integrados na thread principal por frame.
pub const MAX_INTEGRATE_PER_FRAME: usize = 8;

/// Snapshot imutável de um chunk para leitura lock-free nas worker threads.
#[derive(Clone)]
pub struct ChunkSnapshot {
    pub blocks: Box<[BlockId; CHUNK_VOLUME]>,
    pub skylight: Box<[u8; CHUNK_VOLUME]>,
}

impl ChunkSnapshot {
    pub fn from_chunk(chunk: &Chunk) -> Self {
        Self {
            blocks: chunk.blocks.clone(),
            skylight: chunk.skylight.clone(),
        }
    }

    #[inline]
    pub fn get_block(&self, x: usize, y: usize, z: usize) -> BlockId {
        self.blocks[Chunk::index(x, y, z)]
    }

    #[inline]
    pub fn get_skylight(&self, x: usize, y: usize, z: usize) -> u8 {
        self.skylight[Chunk::index(x, y, z)]
    }
}

/// Janela 3x3 de snapshots imutáveis centrada no chunk alvo `[dx + 1][dz + 1]`.
/// `dx, dz in -1..=1`.
pub struct NeighborWindow3x3 {
    pub chunks: [[Option<Arc<ChunkSnapshot>>; 3]; 3],
}

impl NeighborWindow3x3 {
    #[inline]
    pub fn get_block(&self, lx: i32, wy: i32, lz: i32) -> BlockId {
        if wy < 0 || wy >= CHUNK_HEIGHT as i32 {
            return BlockId::Air;
        }
        let cx_off = lx.div_euclid(CHUNK_SIZE as i32);
        let cz_off = lz.div_euclid(CHUNK_SIZE as i32);
        if !(-1..=1).contains(&cx_off) || !(-1..=1).contains(&cz_off) {
            return BlockId::Air;
        }
        let sx = lx.rem_euclid(CHUNK_SIZE as i32) as usize;
        let sz = lz.rem_euclid(CHUNK_SIZE as i32) as usize;

        match &self.chunks[(cx_off + 1) as usize][(cz_off + 1) as usize] {
            Some(snap) => snap.get_block(sx, wy as usize, sz),
            None => BlockId::Air,
        }
    }

    #[inline]
    pub fn get_skylight(&self, lx: i32, wy: i32, lz: i32) -> u8 {
        if wy >= CHUNK_HEIGHT as i32 {
            return MAX_SKYLIGHT;
        }
        if wy < 0 {
            return 0;
        }
        let cx_off = lx.div_euclid(CHUNK_SIZE as i32);
        let cz_off = lz.div_euclid(CHUNK_SIZE as i32);
        if !(-1..=1).contains(&cx_off) || !(-1..=1).contains(&cz_off) {
            return MAX_SKYLIGHT;
        }
        let sx = lx.rem_euclid(CHUNK_SIZE as i32) as usize;
        let sz = lz.rem_euclid(CHUNK_SIZE as i32) as usize;

        match &self.chunks[(cx_off + 1) as usize][(cz_off + 1) as usize] {
            Some(snap) => snap.get_skylight(sx, wy as usize, sz),
            None => MAX_SKYLIGHT,
        }
    }
}

pub struct StageTask {
    pub seed: u64,
    pub coord: ChunkCoord,
    pub target_stage: ChunkStage,
    pub neighbors: NeighborWindow3x3,
}

pub struct StageResult {
    pub seed: u64,
    pub coord: ChunkCoord,
    pub completed_stage: ChunkStage,
    pub blocks: Box<[BlockId; CHUNK_VOLUME]>,
    pub skylight: Box<[u8; CHUNK_VOLUME]>,
}

struct PrioritizedTask {
    priority_score: i32,
    task: StageTask,
}

impl Ord for PrioritizedTask {
    fn cmp(&self, other: &Self) -> Ordering {
        // Menor score (menor distância) = maior prioridade no BinaryHeap (Max-Heap invertido)
        other.priority_score.cmp(&self.priority_score)
    }
}

impl PartialOrd for PrioritizedTask {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Eq for PrioritizedTask {}
impl PartialEq for PrioritizedTask {
    fn eq(&self, other: &Self) -> bool {
        self.priority_score == other.priority_score
    }
}

struct SharedTaskQueue {
    heap: Mutex<BinaryHeap<PrioritizedTask>>,
    cvar: Condvar,
    shutdown: AtomicBool,
}

impl SharedTaskQueue {
    fn new() -> Self {
        Self {
            heap: Mutex::new(BinaryHeap::with_capacity(256)),
            cvar: Condvar::new(),
            shutdown: AtomicBool::new(false),
        }
    }
}

/// Pool persistente de worker threads com fila priorizada e reuso de memória.
pub struct WorldGenPipeline {
    pub context: Arc<WorldGenContext>,
    pub pool: Arc<ResourcePool>,
    queue: Arc<SharedTaskQueue>,
    result_rx: Receiver<StageResult>,
    workers: Vec<JoinHandle<()>>,
    pub snapshots: HashMap<ChunkCoord, Arc<ChunkSnapshot>>,
}

impl WorldGenPipeline {
    pub fn new(seed: u64) -> Self {
        let context = Arc::new(WorldGenContext::with_default_config(seed));
        let pool = Arc::new(ResourcePool::new(64, 256));
        let queue = Arc::new(SharedTaskQueue::new());
        let (result_tx, result_rx) = mpsc::channel::<StageResult>();

        let workers = Self::spawn_workers(&context, &pool, &queue, &result_tx);

        Self {
            context,
            pool,
            queue,
            result_rx,
            workers,
            snapshots: HashMap::new(),
        }
    }

    fn spawn_workers(
        context: &Arc<WorldGenContext>,
        pool: &Arc<ResourcePool>,
        queue: &Arc<SharedTaskQueue>,
        result_tx: &Sender<StageResult>,
    ) -> Vec<JoinHandle<()>> {
        // Reserva 1 núcleo para o loop principal/OpenGL; no mínimo 1 worker thread.
        let num_workers = thread::available_parallelism()
            .map(|n| n.get().saturating_sub(1).max(1))
            .unwrap_or(2)
            .min(4);

        let mut workers = Vec::with_capacity(num_workers);
        for id in 0..num_workers {
            let q = Arc::clone(queue);
            let tx = result_tx.clone();
            let ctx = Arc::clone(context);
            let thread_pool = Arc::clone(pool);

            let handle = thread::Builder::new()
                .name(format!("worldgen-worker-{id}"))
                .spawn(move || worker_loop(q, tx, ctx, thread_pool))
                .expect("Falha ao iniciar worker thread de worldgen");
            workers.push(handle);
        }
        workers
    }

    pub fn reset_with_seed(&mut self, seed: u64) {
        self.snapshots.clear();
        self.shutdown_workers();

        while let Ok(res) = self.result_rx.try_recv() {
            self.recycle_buffers(res.blocks, res.skylight);
        }

        self.context = Arc::new(WorldGenContext::with_default_config(seed));
        self.queue = Arc::new(SharedTaskQueue::new());
        let (result_tx, result_rx) = mpsc::channel::<StageResult>();

        self.workers = Self::spawn_workers(&self.context, &self.pool, &self.queue, &result_tx);
        self.result_rx = result_rx;
    }

    /// Assinatura retrocompatível (1 argumento): prioriza estágios mais avançados.
    #[inline]
    pub fn try_dispatch(&self, task: StageTask) -> bool {
        let stage_bonus = (task.target_stage as i32) * 2;
        self.enqueue_with_score(task, -stage_bonus)
    }

    /// Despacha uma tarefa priorizada pela distância ao `player_chunk`.
    #[inline]
    pub fn try_dispatch_prioritized(&self, task: StageTask, player_chunk: ChunkCoord) -> bool {
        let dx = task.coord.x - player_chunk.x;
        let dz = task.coord.z - player_chunk.z;
        let stage_bonus = (task.target_stage as i32) * 2;
        let priority_score = (dx * dx + dz * dz) - stage_bonus;
        self.enqueue_with_score(task, priority_score)
    }

    #[inline]
    fn enqueue_with_score(&self, task: StageTask, priority_score: i32) -> bool {
        if let Ok(mut heap) = self.queue.heap.lock() {
            heap.push(PrioritizedTask {
                priority_score,
                task,
            });
            self.queue.cvar.notify_one();
            true
        } else {
            false
        }
    }

    /// Remove da fila tarefas de chunks que saíram do raio máximo enquanto o jogador se desloca.
    pub fn prune_out_of_range(&self, player_chunk: ChunkCoord, max_radius: i32) {
        let max_dist_sq = max_radius * max_radius;
        if let Ok(mut heap) = self.queue.heap.lock() {
            if heap.is_empty() {
                return;
            }
            let retained: Vec<PrioritizedTask> = heap
                .drain()
                .filter(|item| {
                    let dx = item.task.coord.x - player_chunk.x;
                    let dz = item.task.coord.z - player_chunk.z;
                    dx * dx + dz * dz <= max_dist_sq
                })
                .collect();
            *heap = BinaryHeap::from(retained);
        }
    }

    #[inline]
    pub fn try_recv_result(&self) -> Option<StageResult> {
        self.result_rx.try_recv().ok()
    }

    /// Drena resultados prontos respeitando tanto o limite de quantidade quanto o orçamento de tempo
    /// (ex: `Duration::from_micros(2500)`), evitando travamentos na thread principal.
    pub fn drain_ready_budgeted(&self, budget: Duration) -> Vec<StageResult> {
        let start = Instant::now();
        let mut ready = Vec::with_capacity(MAX_INTEGRATE_PER_FRAME);

        while ready.len() < MAX_INTEGRATE_PER_FRAME && start.elapsed() < budget {
            match self.result_rx.try_recv() {
                Ok(res) => ready.push(res),
                Err(_) => break,
            }
        }
        ready
    }

    /// Devolve buffers antigos ao pool quando um chunk é atualizado ou descarregado.
    #[inline]
    pub fn recycle_buffers(
        &self,
        blocks: Box<[BlockId; CHUNK_VOLUME]>,
        light: Box<[u8; CHUNK_VOLUME]>,
    ) {
        self.pool
            .release_chunk_data(PooledChunkData { blocks, light });
    }

    pub fn update_snapshot(&mut self, chunk: &Chunk) {
        self.snapshots
            .insert(chunk.coord, Arc::new(ChunkSnapshot::from_chunk(chunk)));
    }

    pub fn remove_snapshot(&mut self, coord: ChunkCoord) {
        self.snapshots.remove(&coord);
    }

    fn shutdown_workers(&mut self) {
        self.queue.shutdown.store(true, AtomicOrdering::Release);
        self.queue.cvar.notify_all();
        for handle in self.workers.drain(..) {
            let _ = handle.join();
        }
    }
}

impl Drop for WorldGenPipeline {
    fn drop(&mut self) {
        self.shutdown_workers();
    }
}

fn worker_loop(
    queue: Arc<SharedTaskQueue>,
    tx: Sender<StageResult>,
    ctx: Arc<WorldGenContext>,
    pool: Arc<ResourcePool>,
) {
    loop {
        let task = {
            let mut heap = match queue.heap.lock() {
                Ok(guard) => guard,
                Err(_) => break,
            };

            while heap.is_empty() && !queue.shutdown.load(AtomicOrdering::Acquire) {
                heap = match queue.cvar.wait(heap) {
                    Ok(guard) => guard,
                    Err(_) => return,
                };
            }

            if queue.shutdown.load(AtomicOrdering::Acquire) && heap.is_empty() {
                break;
            }

            match heap.pop() {
                Some(pt) => pt.task,
                None => continue,
            }
        };

        // Ignora tarefas obsoletas caso o mundo tenha trocado de seed
        if task.seed != ctx.seed {
            continue;
        }

        let (blocks, skylight) =
            execute_stage_pooled(&ctx, &pool, task.coord, task.target_stage, &task.neighbors);

        if tx
            .send(StageResult {
                seed: task.seed,
                coord: task.coord,
                completed_stage: task.target_stage,
                blocks,
                skylight,
            })
            .is_err()
        {
            break;
        }
    }
}

/// Assinatura retrocompatível (4 argumentos) para geração síncrona/direta.
pub fn execute_stage(
    ctx: &WorldGenContext,
    coord: ChunkCoord,
    target_stage: ChunkStage,
    neighbors: &NeighborWindow3x3,
) -> (Box<[BlockId; CHUNK_VOLUME]>, Box<[u8; CHUNK_VOLUME]>) {
    let mut blocks = neighbors.chunks[1][1]
        .as_ref()
        .map(|s| s.blocks.clone())
        .unwrap_or_else(|| Box::new([BlockId::Air; CHUNK_VOLUME]));

    let mut skylight = neighbors.chunks[1][1]
        .as_ref()
        .map(|s| s.skylight.clone())
        .unwrap_or_else(|| Box::new([MAX_SKYLIGHT; CHUNK_VOLUME]));

    run_stage_logic(
        ctx,
        coord,
        target_stage,
        neighbors,
        &mut blocks,
        &mut skylight,
    );
    (blocks, skylight)
}

/// Executa um único estágio do pipeline reutilizando buffers pré-alocados do `ResourcePool`.
pub fn execute_stage_pooled(
    ctx: &WorldGenContext,
    pool: &ResourcePool,
    coord: ChunkCoord,
    target_stage: ChunkStage,
    neighbors: &NeighborWindow3x3,
) -> (Box<[BlockId; CHUNK_VOLUME]>, Box<[u8; CHUNK_VOLUME]>) {
    let mut pooled = pool.acquire_chunk_data();

    if let Some(center) = &neighbors.chunks[1][1] {
        pooled.blocks.copy_from_slice(&center.blocks[..]);
        pooled.light.copy_from_slice(&center.skylight[..]);
    } else {
        pooled.light.fill(MAX_SKYLIGHT);
    }

    run_stage_logic(
        ctx,
        coord,
        target_stage,
        neighbors,
        &mut pooled.blocks,
        &mut pooled.light,
    );

    (pooled.blocks, pooled.light)
}

#[inline]
fn run_stage_logic(
    ctx: &WorldGenContext,
    coord: ChunkCoord,
    target_stage: ChunkStage,
    neighbors: &NeighborWindow3x3,
    blocks: &mut [BlockId; CHUNK_VOLUME],
    skylight: &mut [u8; CHUNK_VOLUME],
) {
    match target_stage {
        ChunkStage::Empty | ChunkStage::Ready => {}
        ChunkStage::BaseTerrain => {
            stage_base_terrain(ctx, coord, blocks);
        }
        ChunkStage::Carved => {
            stage_carve_caves(ctx, coord, neighbors, blocks);
        }
        ChunkStage::Surfaced => {
            stage_surface_rules(ctx, coord, neighbors, blocks);
        }
        ChunkStage::Lit => {
            stage_propagate_lighting(neighbors, blocks, skylight);
        }
    }
}

#[inline(always)]
fn density_index(gx: usize, gy: usize, gz: usize) -> usize {
    gx + gz * DENSITY_GRID_X + gy * DENSITY_GRID_X * DENSITY_GRID_Z
}

/// Estágio 1 (`Empty -> BaseTerrain`):
/// Avalia densidade 3D em grade subamostrada 4x8x4 (5x9x5 = 225 pontos na stack)
/// e aplica interpolação trilinear por sub-célula, reduzindo chamadas de ruído 3D em >32x.
pub fn stage_base_terrain(
    ctx: &WorldGenContext,
    coord: ChunkCoord,
    blocks: &mut [BlockId; CHUNK_VOLUME],
) {
    let cfg = &ctx.config;
    let t_cfg = &cfg.terrain;
    let wx0 = coord.x * CHUNK_SIZE as i32;
    let wz0 = coord.z * CHUNK_SIZE as i32;

    // 1. Pré-computa parâmetros 2D por coluna de vértice da grade (5x5 = 25 colunas)
    let placeholder_col = sample_terrain_column(ctx, wx0 as f32, wz0 as f32);
    let mut cols = [[placeholder_col; DENSITY_GRID_Z]; DENSITY_GRID_X];

    for gx in 0..DENSITY_GRID_X {
        let wx = (wx0 + (gx * DENSITY_CELL_X) as i32) as f32;
        for gz in 0..DENSITY_GRID_Z {
            let wz = (wz0 + (gz * DENSITY_CELL_Z) as i32) as f32;
            cols[gx][gz] = sample_terrain_column(ctx, wx, wz);
        }
    }

    // 2. Avalia densidade 3D somente nos 225 vértices da grade 5x9x5 (alocação estática na stack)
    let mut density_grid = [0.0f32; DENSITY_GRID_LEN];
    for gy in 0..DENSITY_GRID_Y {
        let wy = (gy * DENSITY_CELL_Y) as f32;
        for gz in 0..DENSITY_GRID_Z {
            let wz = (wz0 + (gz * DENSITY_CELL_Z) as i32) as f32;
            for gx in 0..DENSITY_GRID_X {
                let wx = (wx0 + (gx * DENSITY_CELL_X) as i32) as f32;

                let mut d = evaluate_base_density(ctx, &cols[gx][gz], wx, wy, wz);

                // Contribuição opcional de ilhas flutuantes na banda superior
                if cfg.sky_islands.enabled
                    && wy >= cfg.sky_islands.min_y as f32
                    && wy <= cfg.sky_islands.max_y as f32
                {
                    let mask = fbm_2d(
                        ctx.island_seed,
                        wx,
                        wz,
                        cfg.sky_islands.mask_noise.frequency,
                        cfg.sky_islands.mask_noise.octaves,
                        cfg.sky_islands.mask_noise.lacunarity,
                        cfg.sky_islands.mask_noise.gain,
                    );
                    if mask > cfg.sky_islands.mask_threshold {
                        let dy_norm = ((wy - cfg.sky_islands.center_y)
                            / cfg.sky_islands.half_thickness)
                            .abs();
                        if dy_norm < 1.0 {
                            let vertical_falloff = 1.0 - dy_norm * dy_norm;
                            let isl_noise = fbm_3d(
                                ctx.island_seed,
                                wx,
                                wy,
                                wz,
                                cfg.sky_islands.density_noise.frequency,
                                cfg.sky_islands.density_noise.octaves,
                                cfg.sky_islands.density_noise.lacunarity,
                                cfg.sky_islands.density_noise.gain,
                            );
                            let island_d = (mask - cfg.sky_islands.mask_threshold) * 2.5
                                + isl_noise * 0.65
                                - (1.0 - vertical_falloff) * 0.85;
                            if island_d > cfg.sky_islands.density_threshold {
                                d = d.max(island_d - cfg.sky_islands.density_threshold);
                            }
                        }
                    }
                }

                density_grid[density_index(gx, gy, gz)] = d;
            }
        }
    }

    // 3. Interpolação trilinear dentro de cada sub-célula 4x8x4 (zero chamadas de ruído por voxel)
    const INV_DX: f32 = 1.0 / (DENSITY_CELL_X as f32);
    const INV_DY: f32 = 1.0 / (DENSITY_CELL_Y as f32);
    const INV_DZ: f32 = 1.0 / (DENSITY_CELL_Z as f32);

    for cy in 0..(CHUNK_HEIGHT / DENSITY_CELL_Y) {
        let y_base = cy * DENSITY_CELL_Y;
        for cz in 0..(CHUNK_SIZE / DENSITY_CELL_Z) {
            let z_base = cz * DENSITY_CELL_Z;
            for cx in 0..(CHUNK_SIZE / DENSITY_CELL_X) {
                let x_base = cx * DENSITY_CELL_X;

                let c000 = density_grid[density_index(cx, cy, cz)];
                let c100 = density_grid[density_index(cx + 1, cy, cz)];
                let c010 = density_grid[density_index(cx, cy + 1, cz)];
                let c110 = density_grid[density_index(cx + 1, cy + 1, cz)];
                let c001 = density_grid[density_index(cx, cy, cz + 1)];
                let c101 = density_grid[density_index(cx + 1, cy, cz + 1)];
                let c011 = density_grid[density_index(cx, cy + 1, cz + 1)];
                let c111 = density_grid[density_index(cx + 1, cy + 1, cz + 1)];

                for dy in 0..DENSITY_CELL_Y {
                    let ty = dy as f32 * INV_DY;
                    let y = y_base + dy;

                    let p00 = c000 + (c010 - c000) * ty;
                    let p10 = c100 + (c110 - c100) * ty;
                    let p01 = c001 + (c011 - c001) * ty;
                    let p11 = c101 + (c111 - c101) * ty;

                    for dz in 0..DENSITY_CELL_Z {
                        let tz = dz as f32 * INV_DZ;
                        let z = z_base + dz;

                        let e0 = p00 + (p01 - p00) * tz;
                        let e1 = p10 + (p11 - p10) * tz;

                        for dx in 0..DENSITY_CELL_X {
                            let tx = dx as f32 * INV_DX;
                            let x = x_base + dx;

                            let density = e0 + (e1 - e0) * tx;
                            let block = if (y as i32) < t_cfg.bedrock_height || density > 0.0 {
                                BlockId::Stone
                            } else {
                                BlockId::Air
                            };
                            blocks[Chunk::index(x, y, z)] = block;
                        }
                    }
                }
            }
        }
    }
}

/// Estágio 2 (`BaseTerrain -> Carved`):
/// Escava cavernas (Cheese + Spaghetti) preservando piso bedrock e bordas seguras.
pub fn stage_carve_caves(
    ctx: &WorldGenContext,
    coord: ChunkCoord,
    neighbors: &NeighborWindow3x3,
    blocks: &mut [BlockId; CHUNK_VOLUME],
) {
    let c_cfg = &ctx.config.caves;
    if !c_cfg.enabled {
        return;
    }

    let wx0 = coord.x * CHUNK_SIZE as i32;
    let wz0 = coord.z * CHUNK_SIZE as i32;
    let min_y = c_cfg.min_y.max(ctx.config.terrain.bedrock_height) as usize;
    let max_y = (c_cfg.max_y as usize).min(CHUNK_HEIGHT.saturating_sub(2));

    for z in 0..CHUNK_SIZE {
        let wz = (wz0 + z as i32) as f32;
        for x in 0..CHUNK_SIZE {
            let wx = (wx0 + x as i32) as f32;

            // Detecta altura máxima sólida local (incluindo margem 3x3) para proteger superfície rasa
            let mut local_top = 0usize;
            for y in (min_y..CHUNK_HEIGHT).rev() {
                if neighbors.get_block(x as i32, y as i32, z as i32).is_solid() {
                    local_top = y;
                    break;
                }
            }
            let carve_ceiling = local_top
                .saturating_sub(c_cfg.surface_buffer.max(0) as usize)
                .min(max_y);

            for y in min_y..=carve_ceiling {
                let idx = Chunk::index(x, y, z);
                if blocks[idx] == BlockId::Air {
                    continue;
                }

                let wy = y as f32;
                let cheese = fbm_3d(
                    ctx.cave_seed,
                    wx,
                    wy * 1.35,
                    wz,
                    c_cfg.cheese_noise.frequency,
                    c_cfg.cheese_noise.octaves,
                    c_cfg.cheese_noise.lacunarity,
                    c_cfg.cheese_noise.gain,
                );

                let carved = if cheese > c_cfg.cheese_threshold {
                    true
                } else {
                    let sa = fbm_3d(
                        ctx.cave_seed ^ 0x1111_2222_3333_4444,
                        wx,
                        wy * 1.2,
                        wz,
                        c_cfg.spaghetti_a.frequency,
                        c_cfg.spaghetti_a.octaves,
                        c_cfg.spaghetti_a.lacunarity,
                        c_cfg.spaghetti_a.gain,
                    );
                    let sb = fbm_3d(
                        ctx.cave_seed ^ 0x8888_7777_6666_5555,
                        wx,
                        wy * 1.2,
                        wz,
                        c_cfg.spaghetti_b.frequency,
                        c_cfg.spaghetti_b.octaves,
                        c_cfg.spaghetti_b.lacunarity,
                        c_cfg.spaghetti_b.gain,
                    );
                    (sa * sa + sb * sb) < c_cfg.spaghetti_threshold
                };

                if carved {
                    blocks[idx] = BlockId::Air;
                }
            }
        }
    }
}

/// Estágio 3 (`Carved -> Surfaced`):
/// Aplica camadas de superfície (Grama e Terra sobre Pedra exposta ao céu).
pub fn stage_surface_rules(
    _ctx: &WorldGenContext,
    _coord: ChunkCoord,
    _neighbors: &NeighborWindow3x3,
    blocks: &mut [BlockId; CHUNK_VOLUME],
) {
    for z in 0..CHUNK_SIZE {
        for x in 0..CHUNK_SIZE {
            let mut depth_below_air = -1i32;
            for y in (0..CHUNK_HEIGHT).rev() {
                let idx = Chunk::index(x, y, z);
                let b = blocks[idx];
                if b == BlockId::Air {
                    depth_below_air = 0;
                    continue;
                }

                if depth_below_air >= 0 {
                    if b == BlockId::Stone {
                        if depth_below_air == 0 {
                            blocks[idx] = BlockId::Grass;
                        } else if depth_below_air <= 3 {
                            blocks[idx] = BlockId::Dirt;
                        }
                    }
                    depth_below_air += 1;
                }
            }
        }
    }
}

/// Estágio 4 (`Surfaced -> Lit`):
/// Calcula skylight vertical e propaga luz horizontalmente cruzando bordas 3x3 sem emendas.
pub fn stage_propagate_lighting(
    neighbors: &NeighborWindow3x3,
    blocks: &[BlockId; CHUNK_VOLUME],
    skylight: &mut [u8; CHUNK_VOLUME],
) {
    // 1. Propagação vertical primária na coluna
    for z in 0..CHUNK_SIZE {
        for x in 0..CHUNK_SIZE {
            let mut light = MAX_SKYLIGHT;
            for y in (0..CHUNK_HEIGHT).rev() {
                let block = blocks[Chunk::index(x, y, z)];
                if block.is_opaque() {
                    light = 0;
                } else if block.def().transparent && block != BlockId::Air {
                    light = light.saturating_sub(1);
                }
                skylight[Chunk::index(x, y, z)] = light;
            }
        }
    }

    // 2. Relaxação de borda com luz dos vizinhos 3x3 (evita degraus escuros nas fronteiras de chunk)
    const DIRS: [(i32, i32, i32); 6] = [
        (1, 0, 0),
        (-1, 0, 0),
        (0, 0, 1),
        (0, 0, -1),
        (0, 1, 0),
        (0, -1, 0),
    ];

    for y in 0..CHUNK_HEIGHT {
        for z in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                let idx = Chunk::index(x, y, z);
                let block = blocks[idx];
                if block.is_opaque() {
                    continue;
                }
                let atten = if block == BlockId::Air { 1 } else { 2 };
                let mut best = skylight[idx];

                for (dx, dy, dz) in DIRS {
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    let nz = z as i32 + dz;
                    if ny < 0 || ny >= CHUNK_HEIGHT as i32 {
                        continue;
                    }
                    let n_light =
                        if nx >= 0 && nx < CHUNK_SIZE as i32 && nz >= 0 && nz < CHUNK_SIZE as i32 {
                            skylight[Chunk::index(nx as usize, ny as usize, nz as usize)]
                        } else {
                            neighbors.get_skylight(nx, ny, nz)
                        };
                    best = best.max(n_light.saturating_sub(atten));
                }

                skylight[idx] = best;
            }
        }
    }
}
