// src/ecs/world.rs

use std::any::{Any, TypeId};
use std::collections::HashMap;

use super::entity::{EntityAllocator, EntityId};
use super::storage::{AnyStorage, SparseSet};

#[derive(Default)]
pub struct World {
    entities: EntityAllocator,
    storages: HashMap<TypeId, Box<dyn AnyStorage>>,
    resources: HashMap<TypeId, Box<dyn Any + Send + Sync>>,
}

impl World {
    pub fn new() -> Self {
        Self::default()
    }

    // --- Ciclo de Vida de Entidades ---

    pub fn spawn(&mut self) -> EntityId {
        self.entities.allocate()
    }

    pub fn despawn(&mut self, entity: EntityId) -> bool {
        if !self.entities.deallocate(entity) {
            return false;
        }
        for storage in self.storages.values_mut() {
            storage.remove_entity(entity.index);
        }
        true
    }

    #[inline]
    pub fn is_alive(&self, entity: EntityId) -> bool {
        self.entities.is_alive(entity)
    }

    #[inline]
    pub fn entity_count(&self) -> usize {
        self.entities.len()
    }

    #[inline]
    pub fn entity_at_index(&self, index: u32) -> Option<EntityId> {
        self.entities.entity_at_index(index)
    }

    // --- Componentes ---

    pub fn insert<T: Send + Sync + 'static>(&mut self, entity: EntityId, component: T) -> bool {
        if !self.entities.is_alive(entity) {
            return false;
        }
        let storage = self.get_or_create_storage::<T>();
        storage.insert(entity.index, component);
        true
    }

    pub fn remove<T: Send + Sync + 'static>(&mut self, entity: EntityId) -> Option<T> {
        if !self.entities.is_alive(entity) {
            return None;
        }
        self.storage_mut::<T>()?.remove(entity.index)
    }

    #[inline]
    pub fn get<T: Send + Sync + 'static>(&self, entity: EntityId) -> Option<&T> {
        if !self.entities.is_alive(entity) {
            return None;
        }
        self.storage::<T>()?.get(entity.index)
    }

    #[inline]
    pub fn get_mut<T: Send + Sync + 'static>(&mut self, entity: EntityId) -> Option<&mut T> {
        if !self.entities.is_alive(entity) {
            return None;
        }
        self.storage_mut::<T>()?.get_mut(entity.index)
    }

    #[inline]
    pub fn storage<T: Send + Sync + 'static>(&self) -> Option<&SparseSet<T>> {
        self.storages
            .get(&TypeId::of::<T>())?
            .as_any()
            .downcast_ref::<SparseSet<T>>()
    }

    #[inline]
    pub fn storage_mut<T: Send + Sync + 'static>(&mut self) -> Option<&mut SparseSet<T>> {
        self.storages
            .get_mut(&TypeId::of::<T>())?
            .as_any_mut()
            .downcast_mut::<SparseSet<T>>()
    }

    fn get_or_create_storage<T: Send + Sync + 'static>(&mut self) -> &mut SparseSet<T> {
        self.storages
            .entry(TypeId::of::<T>())
            .or_insert_with(|| Box::new(SparseSet::<T>::default()))
            .as_any_mut()
            .downcast_mut::<SparseSet<T>>()
            .expect("TypeId mismatch in component storage")
    }

    // --- Resources (Singletons Globais) ---

    pub fn insert_resource<R: Send + Sync + 'static>(&mut self, resource: R) {
        self.resources.insert(TypeId::of::<R>(), Box::new(resource));
    }

    #[inline]
    pub fn resource<R: Send + Sync + 'static>(&self) -> Option<&R> {
        self.resources.get(&TypeId::of::<R>())?.downcast_ref::<R>()
    }

    #[inline]
    pub fn resource_mut<R: Send + Sync + 'static>(&mut self) -> Option<&mut R> {
        self.resources
            .get_mut(&TypeId::of::<R>())?
            .downcast_mut::<R>()
    }

    #[inline]
    pub fn expect_resource<R: Send + Sync + 'static>(&self) -> &R {
        self.resource::<R>()
            .unwrap_or_else(|| panic!("Missing ECS resource: {}", std::any::type_name::<R>()))
    }

    #[inline]
    pub fn expect_resource_mut<R: Send + Sync + 'static>(&mut self) -> &mut R {
        self.resource_mut::<R>()
            .unwrap_or_else(|| panic!("Missing ECS resource: {}", std::any::type_name::<R>()))
    }
}
