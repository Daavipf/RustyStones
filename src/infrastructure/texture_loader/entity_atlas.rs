use std::collections::HashMap;
use std::fs;
use std::path::Path;

use image::RgbaImage;

use super::entity_fallbacks::generate_entity_fallback_skin;
use super::upload_rgba_texture_nearest;
use crate::components::mobs::MobKind;
use crate::domain::texture_atlas::EntityTextureProvider;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EntitySkinKey {
    Pig,
    Sheep,
    SheepFur,
    Zombie,
    Player,
}

impl EntitySkinKey {
    pub const ALL: [EntitySkinKey; 5] = [
        EntitySkinKey::Pig,
        EntitySkinKey::Sheep,
        EntitySkinKey::SheepFur,
        EntitySkinKey::Zombie,
        EntitySkinKey::Player,
    ];

    pub const MOB_KEYS: [EntitySkinKey; 4] = [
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
            EntitySkinKey::Player => "player",
        }
    }

    #[inline]
    pub const fn default_dimensions(self) -> (u32, u32) {
        match self {
            EntitySkinKey::Pig | EntitySkinKey::Sheep | EntitySkinKey::SheepFur => (64, 32),
            EntitySkinKey::Zombie | EntitySkinKey::Player => (64, 64),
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

/// Metadados pré-calculados da skin do jogador (padrão Minecraft 64x64 ou legado 64x32).
#[derive(Debug, Clone, Copy)]
pub struct PlayerSkinSpec {
    pub width: u32,
    pub height: u32,
    pub is_legacy_64x32: bool,
    pub has_hat: bool,
    pub has_jacket: bool,
    pub has_right_sleeve: bool,
    pub has_left_sleeve: bool,
    pub has_right_pant: bool,
    pub has_left_pant: bool,
}

impl PlayerSkinSpec {
    pub fn from_image(img: &RgbaImage) -> Self {
        let w = img.width().max(64);
        let h = img.height().max(32);
        let is_legacy_64x32 = w == h * 2;
        let scale_x = w / 64;
        let scale_y = if is_legacy_64x32 { h / 32 } else { h / 64 };

        let has_opaque_box = |tx: u32, ty: u32, bw: u32, bh: u32, bd: u32| -> bool {
            let rx = tx * scale_x;
            let ry = ty * scale_y;
            let rw = (bd * 2 + bw * 2) * scale_x;
            let rh = (bd + bh) * scale_y;
            for py in ry..(ry + rh).min(img.height()) {
                for px in rx..(rx + rw).min(img.width()) {
                    if img.get_pixel(px, py).0[3] >= 128 {
                        return true;
                    }
                }
            }
            false
        };

        let has_hat = has_opaque_box(32, 0, 8, 8, 8);
        let (has_jacket, has_right_sleeve, has_left_sleeve, has_right_pant, has_left_pant) =
            if is_legacy_64x32 {
                (false, false, false, false, false)
            } else {
                (
                    has_opaque_box(16, 32, 8, 12, 4),
                    has_opaque_box(40, 32, 4, 12, 4),
                    has_opaque_box(48, 48, 4, 12, 4),
                    has_opaque_box(0, 32, 4, 12, 4),
                    has_opaque_box(0, 48, 4, 12, 4),
                )
            };

        Self {
            width: img.width(),
            height: img.height(),
            is_legacy_64x32,
            has_hat,
            has_jacket,
            has_right_sleeve,
            has_left_sleeve,
            has_right_pant,
            has_left_pant,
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
    player_spec: PlayerSkinSpec,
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

        let player_spec = skins
            .get(&EntitySkinKey::Player)
            .map(|e| PlayerSkinSpec::from_image(&e.image))
            .unwrap_or_else(|| PlayerSkinSpec {
                width: 64,
                height: 64,
                is_legacy_64x32: false,
                has_hat: false,
                has_jacket: false,
                has_right_sleeve: false,
                has_left_sleeve: false,
                has_right_pant: false,
                has_left_pant: false,
            });

        Ok(Self { skins, player_spec })
    }

    #[inline]
    pub fn texture(&self, key: EntitySkinKey) -> Option<glow::Texture> {
        self.skins.get(&key).map(|entry| entry.texture)
    }

    #[inline]
    pub fn image(&self, key: EntitySkinKey) -> Option<&RgbaImage> {
        self.skins.get(&key).map(|entry| &entry.image)
    }

    #[inline]
    pub fn player_spec(&self) -> PlayerSkinSpec {
        self.player_spec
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

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgba};

    #[test]
    fn fallback_player_skin_has_64x64_standard_and_overlays() {
        let img = generate_entity_fallback_skin(EntitySkinKey::Player);
        assert_eq!((img.width(), img.height()), (64, 64));

        let spec = PlayerSkinSpec::from_image(&img);
        assert!(!spec.is_legacy_64x32);
        assert!(spec.has_hat);
        assert!(spec.has_jacket);
        assert!(spec.has_right_sleeve);
        assert!(spec.has_left_sleeve);
        assert!(spec.has_right_pant);
        assert!(spec.has_left_pant);
    }

    #[test]
    fn legacy_64x32_skin_disables_body_and_limb_overlays() {
        let img: RgbaImage = ImageBuffer::from_pixel(64, 32, Rgba([255, 255, 255, 255]));
        let spec = PlayerSkinSpec::from_image(&img);
        assert!(spec.is_legacy_64x32);
        assert!(spec.has_hat);
        assert!(!spec.has_jacket);
        assert!(!spec.has_right_sleeve);
        assert!(!spec.has_left_sleeve);
        assert!(!spec.has_right_pant);
        assert!(!spec.has_left_pant);
    }
}
