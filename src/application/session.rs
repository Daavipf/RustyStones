use glam::{IVec3, Vec3};

use crate::application::game_state::ActiveUiOverlay;
use crate::domain::block::{BlockId, BlockInteraction};
use crate::domain::block_breaking::{BlockBreaker, BreakOutcome};
use crate::domain::crafting::catalog::RecipeCatalog;
use crate::domain::crafting::{CraftingSession, RecipeBook};
use crate::domain::events::EventBus;
use crate::domain::inventory::{FoodType, Inventory, ItemCategory, ItemId, ItemStack};
use crate::domain::physics::Aabb;
use crate::domain::player::Player;
use crate::domain::ports::WorldAccess;
use crate::domain::raycast::{RayTarget, RaycastHit};
use crate::domain::workstation::WorkstationKind;
use crate::domain::world_time::WorldTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecondaryActionOutcome {
    None,
    OpenWorkstation(WorkstationKind),
    PlacedBlock,
}

/// Agrupa o estado de domínio e entidades ativas de uma sessão de jogo.
pub struct WorldSession {
    pub player: Player,
    pub spawn_pos: Vec3,
    pub inventory: Inventory,
    pub crafting: CraftingSession,
    pub active_overlay: ActiveUiOverlay,
    /// Estado da quebra progressiva do bloco mirado (botão esquerdo mantido).
    pub block_breaker: BlockBreaker,
    pub pending_drops: Vec<(ItemId, u8, Vec3)>,
    pub game_events: EventBus,
    pub world_time: WorldTime,
    pub recipe_catalog: RecipeCatalog,
}

impl WorldSession {
    /// Cria uma nova sessão com inventário inicial, mobs iniciais e estado limpo.
    pub fn new(
        seed: u64,
        spawn_pos: Vec3,
        pig_pos: Vec3,
        sheep_pos: Vec3,
        zombie_pos: Vec3,
        recipe_catalog: RecipeCatalog,
    ) -> Self {
        let player = Player::new(spawn_pos);

        let mut inventory = Inventory::new();
        inventory.add_item(ItemId::Food(FoodType::Apple), 4);
        inventory.add_item(ItemId::Food(FoodType::CookedBeef), 4);

        let pending_drops = Vec::new();
        /*let drop_world = DropWorld::new();
        let mut entity_world = EntityWorld::new(seed);
        entity_world.spawn(MobKind::Pig, pig_pos);
        entity_world.spawn(MobKind::Sheep, sheep_pos);
        let _ = zombie_pos;*/

        let world_time = WorldTime::new();
        let game_events = EventBus::new();

        Self {
            player,
            spawn_pos,
            inventory,
            crafting: CraftingSession::new(WorkstationKind::PlayerInventory2x2),
            active_overlay: ActiveUiOverlay::None,
            block_breaker: BlockBreaker::new(),
            pending_drops,
            game_events,
            world_time,
            recipe_catalog,
        }
    }

    /// Reinicia completamente a sessão com uma nova seed e novas posições iniciais.
    pub fn reset(
        &mut self,
        seed: u64,
        spawn_pos: Vec3,
        pig_pos: Vec3,
        sheep_pos: Vec3,
        zombie_pos: Vec3,
    ) {
        let catalog = self.recipe_catalog.clone();
        *self = Self::new(seed, spawn_pos, pig_pos, sheep_pos, zombie_pos, catalog);
    }

    /// Reinicia o jogador no ponto de spawn e limpa drops e eventos pendentes.
    pub fn respawn(&mut self) {
        self.player.respawn(self.spawn_pos, &mut self.inventory);
        //self.drop_world = DropWorld::new();
        self.pending_drops = Vec::new();
        self.game_events = EventBus::new();
        self.active_overlay = ActiveUiOverlay::None;
        self.crafting = CraftingSession::default();
        self.block_breaker.reset();
    }

    #[inline]
    pub fn is_ui_open(&self) -> bool {
        self.active_overlay.is_open()
    }

    /// Abre o inventário padrão do jogador (grade 2x2).
    pub fn open_player_inventory(&mut self) {
        if self.active_overlay.is_open() {
            self.return_crafting_inputs_or_drop();
        }
        self.crafting = CraftingSession::new(WorkstationKind::PlayerInventory2x2);
        self.active_overlay = ActiveUiOverlay::PlayerInventory;
    }

    /// Abre uma estação de trabalho externa (ex.: `WorkstationKind::CraftingTable3x3`).
    pub fn open_workstation(&mut self, station: WorkstationKind) {
        if self.active_overlay.is_open() {
            self.return_crafting_inputs_or_drop();
        }
        self.crafting = CraftingSession::new(station);
        self.active_overlay = ActiveUiOverlay::Workstation(station);
    }

    /// Fecha qualquer overlay modal ativo (E ou ESC), devolvendo cursor e grade ao inventário.
    pub fn close_active_ui(&mut self) {
        self.return_cursor_item_or_drop();
        self.return_crafting_inputs_or_drop();
        self.active_overlay = ActiveUiOverlay::None;
    }

    /// Tenta posicionar o bloco selecionado na hotbar, retornando `true` se houve alteração no mundo.
    pub fn place_selected_block<W: WorldAccess>(&mut self, world: &mut W, hit: RaycastHit) -> bool {
        let Some(selected_stack) = self.inventory.selected_stack() else {
            return false;
        };

        if selected_stack.item.category() != ItemCategory::Block {
            return false;
        }

        let Some(block_to_place) = selected_stack.item.as_block() else {
            return false;
        };

        let target = hit.block_pos + hit.face_normal;
        let block_aabb = Aabb {
            min: target.as_vec3(),
            max: target.as_vec3() + Vec3::ONE,
        };

        if self.player.current_aabb().overlaps(&block_aabb) {
            return false;
        }

        if world.set_block(target.x, target.y, target.z, block_to_place) {
            self.inventory.consume_selected_one();
            return true;
        }

        false
    }

    /// Ordem de precedência do clique direito:
    /// 1. Comer (tratado continuamente em `Player::step_survival` enquanto `secondary_held` e com fome).
    /// 2. Se `!player.is_sneaking` e o bloco mirado possui `BlockInteraction::OpenWorkstation(kind)`,
    ///    abre a estação e retorna `SecondaryActionOutcome::OpenWorkstation(kind)`.
    /// 3. Caso contrário, tenta posicionar o bloco selecionado na hotbar.
    pub fn handle_secondary_action<W: WorldAccess>(
        &mut self,
        world: &mut W,
        block_hit: Option<RaycastHit>,
    ) -> SecondaryActionOutcome {
        // 1. Se o jogador está ativamente comendo, não dispara interação nem colocação
        if self.player.is_eating {
            return SecondaryActionOutcome::None;
        }

        let Some(hit) = block_hit else {
            return SecondaryActionOutcome::None;
        };

        // 2. Interação com blocos especiais quando não estiver agachado (Shift)
        if !self.player.is_sneaking {
            let target_block = world.get_block(hit.block_pos.x, hit.block_pos.y, hit.block_pos.z);
            match target_block.interaction() {
                BlockInteraction::OpenWorkstation(kind) => {
                    self.open_workstation(kind);
                    return SecondaryActionOutcome::OpenWorkstation(kind);
                }
                BlockInteraction::None => {}
            }
        }

        // 3. Fallback: colocação do bloco selecionado na hotbar
        if self.place_selected_block(world, hit) {
            SecondaryActionOutcome::PlacedBlock
        } else {
            SecondaryActionOutcome::None
        }
    }

    /// Devolve ao inventário o item preso no cursor (ao fechar a UI) ou o dropa no mundo se estiver cheio.
    pub fn return_cursor_item_or_drop(&mut self) {
        if let Some(cur) = self.inventory.cursor_stack.take() {
            self.give_or_drop_stack(cur);
        }
    }

    /// Devolve ao inventário todos os itens remanescentes na grade de crafting ou os dropa no mundo.
    pub fn return_crafting_inputs_or_drop(&mut self) {
        for stack in self.crafting.drain_inputs() {
            self.give_or_drop_stack(stack);
        }
    }

    fn give_or_drop_stack(&mut self, stack: ItemStack) {
        let rem = self.inventory.add_item(stack.item, stack.count);
        if rem > 0 {
            self.pending_drops
                .push((stack.item, rem, self.player.eye_position()));
        }
    }

    /// Delega clique em slot de entrada da grade de crafting e atualiza o output reativamente.
    pub fn click_crafting_input(&mut self, index: usize, right_click: bool) {
        let book = RecipeBook::new(&self.recipe_catalog);
        self.crafting.handle_input_click(
            index,
            right_click,
            &mut self.inventory.cursor_stack,
            &book,
        );
    }

    /// Delega clique no slot de saída da grade de crafting.
    pub fn click_crafting_output(&mut self) -> bool {
        let book = RecipeBook::new(&self.recipe_catalog);
        self.crafting
            .handle_output_click(&mut self.inventory.cursor_stack, &book)
    }

    /// Tenta quebrar o bloco na posição informada e gerar os respectivos drops no mundo.
    pub fn break_block<W: WorldAccess>(&mut self, world: &mut W, block_pos: IVec3) {
        let broken = world.get_block(block_pos.x, block_pos.y, block_pos.z);
        if !broken.is_breakable() {
            return;
        }

        world.set_block(block_pos.x, block_pos.y, block_pos.z, BlockId::Air);
        let center = block_pos.as_vec3() + Vec3::splat(0.5);

        if let Some(drop_block) = broken.drop_block() {
            self.pending_drops
                .push((ItemId::Block(drop_block), 1, center));
        }

        if broken == BlockId::Leaves
            && ((block_pos.x.wrapping_mul(31) ^ block_pos.z.wrapping_mul(17)) & 7 == 0)
        {
            self.pending_drops
                .push((ItemId::Food(FoodType::Apple), 1, center));
        }
    }

    /// Executa a ação primária de disparo único (clique esquerdo): ataca a entidade mirada.
    ///
    /// Blocos **não** são mais quebrados aqui: a quebra é progressiva e acontece em
    /// `update_block_breaking` enquanto o botão permanece pressionado.
    pub fn handle_primary_action(
        &mut self,
        ecs: &mut crate::ecs::World,
        ray_target: Option<RayTarget>,
    ) {
        if let Some(RayTarget::Entity(ent_hit)) = ray_target {
            let weapon_damage = self.inventory.held_attack_damage();
            crate::systems::mobs::damage_mob_ecs(
                ecs,
                ent_hit.entity_index,
                weapon_damage,
                self.player.position,
            );
        }
    }

    /// Avança a quebra progressiva do bloco mirado.
    ///
    /// Deve ser chamado **todo frame** em `Playing` (inclusive com o botão solto) para que o
    /// progresso seja descartado ao soltar o botão, trocar de alvo ou abrir uma UI.
    /// Retorna `true` enquanto o jogador está ativamente minerando (usado para animar o braço).
    pub fn update_block_breaking<W: WorldAccess>(
        &mut self,
        world: &mut W,
        dt: f32,
        holding: bool,
        ray_target: Option<RayTarget>,
    ) -> bool {
        let holding = holding && !self.is_ui_open();
        let target = match ray_target {
            Some(RayTarget::Block(hit)) => Some((
                hit.block_pos,
                world.get_block(hit.block_pos.x, hit.block_pos.y, hit.block_pos.z),
            )),
            _ => None,
        };

        match self.block_breaker.update(dt, holding, target) {
            BreakOutcome::Idle => false,
            BreakOutcome::Progressing => true,
            BreakOutcome::Broken(pos) => {
                self.break_block(world, pos);
                true
            }
        }
    }
}
