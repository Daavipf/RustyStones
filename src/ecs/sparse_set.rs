use std::any::Any;

pub type Entity = u32;

pub trait ComponentStorage: Any {
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
    fn remove_entity(&mut self, entity: Entity);
}

pub struct SparseSet<T: 'static> {
    sparse: Vec<Option<usize>>,
    dense_entities: Vec<Entity>,
    dense_data: Vec<T>,
}

impl<T: 'static> Default for SparseSet<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: 'static> SparseSet<T> {
    pub fn new() -> Self {
        Self {
            sparse: Vec::new(),
            dense_entities: Vec::new(),
            dense_data: Vec::new(),
        }
    }

    pub fn insert(&mut self, entity: Entity, value: T) {
        let idx = entity as usize;
        if idx >= self.sparse.len() {
            self.sparse.resize(idx + 1, None);
        }
        if let Some(dense_idx) = self.sparse[idx] {
            self.dense_data[dense_idx] = value;
        } else {
            let dense_idx = self.dense_data.len();
            self.sparse[idx] = Some(dense_idx);
            self.dense_entities.push(entity);
            self.dense_data.push(value);
        }
    }

    pub fn get(&self, entity: Entity) -> Option<&T> {
        let dense_idx = (*self.sparse.get(entity as usize)?)?;
        self.dense_data.get(dense_idx)
    }

    pub fn get_mut(&mut self, entity: Entity) -> Option<&mut T> {
        let dense_idx = (*self.sparse.get(entity as usize)?)?;
        self.dense_data.get_mut(dense_idx)
    }

    pub fn remove(&mut self, entity: Entity) -> Option<T> {
        let idx = entity as usize;
        let dense_idx = (*self.sparse.get(idx)?)?;
        self.sparse[idx] = None;

        let last_idx = self.dense_data.len() - 1;
        let removed_value = self.dense_data.swap_remove(dense_idx);
        self.dense_entities.swap_remove(dense_idx);

        if dense_idx < last_idx {
            let moved_entity = self.dense_entities[dense_idx];
            self.sparse[moved_entity as usize] = Some(dense_idx);
        }

        Some(removed_value)
    }

    pub fn iter(&self) -> impl Iterator<Item = (Entity, &T)> {
        self.dense_entities
            .iter()
            .copied()
            .zip(self.dense_data.iter())
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (Entity, &mut T)> {
        self.dense_entities
            .iter()
            .copied()
            .zip(self.dense_data.iter_mut())
    }
}

impl<T: 'static> ComponentStorage for SparseSet<T> {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn remove_entity(&mut self, entity: Entity) {
        self.remove(entity);
    }
}
