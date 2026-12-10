use std::any::{Any, TypeId};
use std::collections::HashMap;

use super::sparse_set::{ComponentStorage, Entity, SparseSet};

#[derive(Default)]
pub struct World {
    next_entity: Entity,
    free_entities: Vec<Entity>,
    storages: HashMap<TypeId, Box<dyn ComponentStorage>>,
    resources: HashMap<TypeId, Box<dyn Any>>,
}

impl World {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn spawn(&mut self) -> Entity {
        if let Some(id) = self.free_entities.pop() {
            id
        } else {
            let id = self.next_entity;
            self.next_entity += 1;
            id
        }
    }

    pub fn despawn(&mut self, entity: Entity) {
        for storage in self.storages.values_mut() {
            storage.remove_entity(entity);
        }
        self.free_entities.push(entity);
    }

    pub fn insert_component<T: 'static>(&mut self, entity: Entity, component: T) {
        let type_id = TypeId::of::<T>();
        let storage = self
            .storages
            .entry(type_id)
            .or_insert_with(|| Box::new(SparseSet::<T>::new()));
        storage
            .as_any_mut()
            .downcast_mut::<SparseSet<T>>()
            .unwrap()
            .insert(entity, component);
    }

    pub fn get_storage<T: 'static>(&self) -> Option<&SparseSet<T>> {
        self.storages
            .get(&TypeId::of::<T>())?
            .as_any()
            .downcast_ref::<SparseSet<T>>()
    }

    pub fn get_storage_mut<T: 'static>(&mut self) -> Option<&mut SparseSet<T>> {
        self.storages
            .get_mut(&TypeId::of::<T>())?
            .as_any_mut()
            .downcast_mut::<SparseSet<T>>()
    }

    pub fn insert_resource<T: 'static>(&mut self, resource: T) {
        self.resources.insert(TypeId::of::<T>(), Box::new(resource));
    }

    pub fn resource<T: 'static>(&self) -> &T {
        self.resources
            .get(&TypeId::of::<T>())
            .expect("Resource missing")
            .downcast_ref::<T>()
            .unwrap()
    }

    pub fn resource_mut<T: 'static>(&mut self) -> &mut T {
        self.resources
            .get_mut(&TypeId::of::<T>())
            .expect("Resource missing")
            .downcast_mut::<T>()
            .unwrap()
    }
}
