use glam::{IVec3, Vec3};

use crate::domain::block::BlockId;
use crate::domain::entity::{EntityWorld, MobKind};
use crate::domain::events::EventBus;
use crate::domain::inventory::{FoodType, Inventory, ItemCategory, ItemId};
use crate::domain::item_drop::DropWorld;
use crate::domain::physics::Aabb;
use crate::domain::player::Player;
use crate::domain::ports::WorldAccess;
use crate::domain::raycast::{RayTarget, RaycastHit};
use crate::domain::world_time::WorldTime;

/// Agrupa o estado de domínio e entidades ativas de uma sessão de jogo.
pub struct WorldSession {
    pub player: Player,
    pub spawn_pos: Vec3,
    pub inventory: Inventory,
    pub drop_world: DropWorld,
    pub entity_world: EntityWorld,
    pub game_events: EventBus,
    pub world_time: WorldTime,
}

impl WorldSession {
    /// Cria uma nova sessão com inventário inicial, mobs iniciais e estado limpo.
    pub fn new(
        seed: u64,
        spawn_pos: Vec3,
        pig_pos: Vec3,
        sheep_pos: Vec3,
        zombie_pos: Vec3,
    ) -> Self {
        let player = Player::new(spawn_pos);

        let mut inventory = Inventory::new();
        inventory.add_item(ItemId::Food(FoodType::Apple), 4);
        inventory.add_item(ItemId::Food(FoodType::CookedBeef), 4);

        let drop_world = DropWorld::new();

        let mut entity_world = EntityWorld::new(seed);
        entity_world.spawn(MobKind::Pig, pig_pos);
        entity_world.spawn(MobKind::Sheep, sheep_pos);
        entity_world.spawn(MobKind::Zombie, zombie_pos);

        let world_time = WorldTime::new();
        let game_events = EventBus::new();

        Self {
            player,
            spawn_pos,
            inventory,
            drop_world,
            entity_world,
            game_events,
            world_time,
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
        *self = Self::new(seed, spawn_pos, pig_pos, sheep_pos, zombie_pos);
    }

    /// Reinicia o jogador no ponto de spawn e limpa drops e eventos pendentes.
    pub fn respawn(&mut self) {
        self.player.respawn(self.spawn_pos, &mut self.inventory);
        self.drop_world = DropWorld::new();
        self.game_events = EventBus::new();
    }

    /// Devolve ao inventário o item preso no cursor (ao fechar a UI) ou o dropa no mundo se estiver cheio.
    pub fn return_cursor_item_or_drop(&mut self) {
        if let Some(cur) = self.inventory.cursor_stack.take() {
            let rem = self.inventory.add_item(cur.item, cur.count);
            if rem > 0 {
                self.drop_world
                    .spawn_drop(cur.item, rem, self.player.eye_position());
            }
        }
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
            self.drop_world
                .spawn_drop(ItemId::Block(drop_block), 1, center);
        }

        if broken == BlockId::Leaves
            && ((block_pos.x.wrapping_mul(31) ^ block_pos.z.wrapping_mul(17)) & 7 == 0)
        {
            self.drop_world
                .spawn_drop(ItemId::Food(FoodType::Apple), 1, center);
        }
    }

    /// Tenta posicionar o bloco selecionado na hotbar na face atingida pelo raycast,
    /// verificando colisão AABB com o jogador antes de modificar o mundo.
    pub fn place_selected_block<W: WorldAccess>(&mut self, world: &mut W, hit: RaycastHit) {
        let Some(selected_stack) = self.inventory.selected_stack() else {
            return;
        };

        if selected_stack.item.category() != ItemCategory::Block {
            return;
        }

        let Some(block_to_place) = selected_stack.item.as_block() else {
            return;
        };

        let target = hit.block_pos + hit.face_normal;
        let block_aabb = Aabb {
            min: target.as_vec3(),
            max: target.as_vec3() + Vec3::ONE,
        };

        if self.player.current_aabb().overlaps(&block_aabb) {
            return;
        }

        if world.set_block(target.x, target.y, target.z, block_to_place) {
            self.inventory.consume_selected_one();
        }
    }

    /// Executa a ação primária (clique esquerdo): ataca entidade ou quebra bloco atingido.
    pub fn handle_primary_action<W: WorldAccess>(
        &mut self,
        world: &mut W,
        ray_target: Option<RayTarget>,
    ) {
        match ray_target {
            Some(RayTarget::Entity(ent_hit)) => {
                let weapon_damage = self.inventory.held_attack_damage();
                self.entity_world.damage_entity(
                    ent_hit.entity_id,
                    weapon_damage,
                    self.player.position,
                );
            }
            Some(RayTarget::Block(hit)) => {
                self.break_block(world, hit.block_pos);
            }
            None => {}
        }
    }
}
