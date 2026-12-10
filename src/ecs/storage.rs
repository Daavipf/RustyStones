// src/ecs/storage.rs

use std::any::Any;

/// Interface type-erased para permitir remover componentes de uma entidade
/// em todos os storages quando ela for despawnada.
pub trait AnyStorage: Send + Sync {
    fn remove_entity(&mut self, entity_index: u32) -> bool;
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

/// Armazenamento Sparse-Set contíguo na memória para um tipo de componente `T`.
pub struct SparseSet<T> {
    sparse: Vec<Option<usize>>,
    dense_entities: Vec<u32>,
    dense_data: Vec<T>,
}

impl<T> Default for SparseSet<T> {
    fn default() -> Self {
        Self {
            sparse: Vec::new(),
            dense_entities: Vec::new(),
            dense_data: Vec::new(),
        }
    }
}

impl<T> SparseSet<T> {
    pub fn insert(&mut self, entity_index: u32, component: T) {
        let idx = entity_index as usize;
        if idx >= self.sparse.len() {
            self.sparse.resize(idx + 1, None);
        }

        if let Some(dense_idx) = self.sparse[idx] {
            self.dense_data[dense_idx] = component;
        } else {
            let dense_idx = self.dense_data.len();
            self.sparse[idx] = Some(dense_idx);
            self.dense_entities.push(entity_index);
            self.dense_data.push(component);
        }
    }

    pub fn remove(&mut self, entity_index: u32) -> Option<T> {
        let idx = entity_index as usize;
        let dense_idx = (*self.sparse.get(idx)?)?;

        let last_dense_idx = self.dense_data.len() - 1;
        let moved_entity = self.dense_entities[last_dense_idx];

        self.dense_entities.swap(dense_idx, last_dense_idx);
        self.dense_data.swap(dense_idx, last_dense_idx);

        self.sparse[moved_entity as usize] = Some(dense_idx);
        self.sparse[idx] = None;

        self.dense_entities.pop();
        self.dense_data.pop()
    }

    #[inline]
    pub fn get(&self, entity_index: u32) -> Option<&T> {
        let dense_idx = (*self.sparse.get(entity_index as usize)?)?;
        self.dense_data.get(dense_idx)
    }

    #[inline]
    pub fn get_mut(&mut self, entity_index: u32) -> Option<&mut T> {
        let dense_idx = (*self.sparse.get(entity_index as usize)?)?;
        self.dense_data.get_mut(dense_idx)
    }

    #[inline]
    pub fn contains(&self, entity_index: u32) -> bool {
        self.sparse
            .get(entity_index as usize)
            .copied()
            .flatten()
            .is_some()
    }

    /// Retorna slices paralelos contíguos para iteração DOD ultrarrápida.
    #[inline]
    pub fn iter(&self) -> impl Iterator<Item = (u32, &T)> {
        self.dense_entities
            .iter()
            .copied()
            .zip(self.dense_data.iter())
    }

    #[inline]
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (u32, &mut T)> {
        self.dense_entities
            .iter()
            .copied()
            .zip(self.dense_data.iter_mut())
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.dense_data.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.dense_data.is_empty()
    }
}

impl<T: Send + Sync + 'static> AnyStorage for SparseSet<T> {
    fn remove_entity(&mut self, entity_index: u32) -> bool {
        self.remove(entity_index).is_some()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
