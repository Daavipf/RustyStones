use std::collections::HashMap;
use std::fs;
use std::path::Path;

use image::RgbaImage;

use super::entity_fallbacks::generate_entity_fallback_skin;
use super::upload_rgba_texture_nearest;
use crate::domain::entity::MobKind;
use crate::domain::texture_atlas::EntityTextureProvider;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EntitySkinKey {
    Pig,
    Sheep,
    SheepFur,
    Zombie,
}

impl EntitySkinKey {
    pub const ALL: [EntitySkinKey; 4] = [
        EntitySkinKey::Pig,
        EntitySkinKey::Sheep,
        EntitySkinKey::SheepFur,
        EntitySkinKey::Zombie,
    ];

    #[inline]
    pub const fn file_stem(self) -> &'static str {
        match self {
            EntitySkinKey::Pig => "pig",
            EntitySkinKey::Sheep => "sheep",
            EntitySkinKey::SheepFur => "sheep_fur",
            EntitySkinKey::Zombie => "zombie",
        }
    }

    #[inline]
    pub const fn default_dimensions(self) -> (u32, u32) {
        match self {
            EntitySkinKey::Pig | EntitySkinKey::Sheep | EntitySkinKey::SheepFur => (64, 32),
            EntitySkinKey::Zombie => (64, 64),
        }
    }

    #[inline]
    pub const fn base_skin_for_mob(kind: MobKind) -> Self {
        match kind {
            MobKind::Pig => EntitySkinKey::Pig,
            MobKind::Sheep => EntitySkinKey::Sheep,
            MobKind::Zombie => EntitySkinKey::Zombie,
        }
    }

    #[inline]
    pub const fn overlay_skin_for_mob(kind: MobKind) -> Option<Self> {
        match kind {
            MobKind::Sheep => Some(EntitySkinKey::SheepFur),
            MobKind::Pig | MobKind::Zombie => None,
        }
    }
}

pub struct EntitySkinEntry {
    pub texture: glow::Texture,
    pub image: RgbaImage,
}

/// Gerenciador de texturas de entidades (skins 64x32 e 64x64 no padrão Minecraft).
/// Usa texturas individuais por skin sem mipmaps box-filter para preservar transparência nítida.
pub struct EntityTextureAtlas {
    skins: HashMap<EntitySkinKey, EntitySkinEntry>,
}

impl EntityTextureAtlas {
    pub unsafe fn load(gl: &glow::Context, entity_dir: &Path) -> Result<Self, String> {
        let mut skins = HashMap::with_capacity(EntitySkinKey::ALL.len());

        for key in EntitySkinKey::ALL {
            let path = entity_dir.join(format!("{}.png", key.file_stem()));
            let img = if path.exists() {
                image::open(&path)
                    .map(|i| i.to_rgba8())
                    .unwrap_or_else(|_| generate_entity_fallback_skin(key))
            } else {
                let fallback = generate_entity_fallback_skin(key);
                let _ = fs::create_dir_all(entity_dir);
                let _ = fallback.save(&path);
                fallback
            };

            let texture = upload_rgba_texture_nearest(gl, &img)?;
            skins.insert(
                key,
                EntitySkinEntry {
                    texture,
                    image: img,
                },
            );
        }

        Ok(Self { skins })
    }

    #[inline]
    pub fn texture(&self, key: EntitySkinKey) -> Option<glow::Texture> {
        self.skins.get(&key).map(|entry| entry.texture)
    }

    #[inline]
    pub fn image(&self, key: EntitySkinKey) -> Option<&RgbaImage> {
        self.skins.get(&key).map(|entry| &entry.image)
    }
}

impl EntityTextureProvider for EntityTextureAtlas {
    #[inline]
    fn skin_dimensions(&self, kind: MobKind) -> (u32, u32) {
        let key = EntitySkinKey::base_skin_for_mob(kind);
        self.skins
            .get(&key)
            .map(|e| (e.image.width(), e.image.height()))
            .unwrap_or_else(|| key.default_dimensions())
    }

    #[inline]
    fn fur_dimensions(&self, kind: MobKind) -> Option<(u32, u32)> {
        let key = EntitySkinKey::overlay_skin_for_mob(kind)?;
        Some(
            self.skins
                .get(&key)
                .map(|e| (e.image.width(), e.image.height()))
                .unwrap_or_else(|| key.default_dimensions()),
        )
    }
}
