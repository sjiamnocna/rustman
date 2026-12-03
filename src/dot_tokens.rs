//! Baked collectible (dot) sprites from paths in `dotToken:`, embedded by `build.rs`.

#[allow(dead_code)]
mod baked {
    include!(concat!(env!("OUT_DIR"), "/baked_tokens.rs"));
}
use baked::{BakedDotToken, baked_dot_token};

use bevy::asset::RenderAssetUsages;
use bevy::image::{BevyDefault, Image, ImageSampler};
use bevy::prelude::{Assets, Color, ColorMaterial, Handle, default};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

const DEFAULT_TOKEN_PATH: &str = "tokens/default.bmp";

/// Resolve `dotToken` relative path (under `maps/`), else baked default, else `None` (solid pellet).
pub fn resolve_dot_token(level_token: &str) -> Option<&'static BakedDotToken> {
    let key = level_token.trim().replace('\\', "/");
    if !key.is_empty() {
        return baked_dot_token(&key);
    }
    baked_dot_token(DEFAULT_TOKEN_PATH)
}

pub fn token_to_image(token: &BakedDotToken) -> Image {
    let mut img = Image::new(
        Extent3d {
            width: token.width,
            height: token.height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        token.rgba.to_vec(),
        TextureFormat::bevy_default(),
        RenderAssetUsages::default(),
    );
    img.sampler = ImageSampler::nearest();
    img
}

/// Textured material for a baked token (caller tracks handles for cleanup).
pub fn token_material(
    token: &BakedDotToken,
    images: &mut Assets<Image>,
    materials: &mut Assets<ColorMaterial>,
) -> (Handle<ColorMaterial>, Handle<Image>) {
    let image = images.add(token_to_image(token));
    let material = materials.add(ColorMaterial {
        color: Color::WHITE,
        texture: Some(image.clone()),
        ..default()
    });
    (material, image)
}

/// Plain yellow pellet when no token is baked for this level.
pub fn solid_pellet_material(materials: &mut Assets<ColorMaterial>) -> Handle<ColorMaterial> {
    materials.add(ColorMaterial::from_color(Color::srgb(0.95, 0.95, 0.6)))
}
