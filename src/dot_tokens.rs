//! Baked collectible (dot) sprites from paths in `dotToken:`, embedded by `build.rs`.

#[allow(dead_code)]
mod baked {
    include!(concat!(env!("OUT_DIR"), "/baked_tokens.rs"));
}
use baked::{BakedDotToken, baked_dot_token};

use bevy::asset::RenderAssetUsages;
use bevy::image::{Image, ImageSampler};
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
        TextureFormat::Rgba8UnormSrgb,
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

/// Average colour of the visible pixels, used to tint the streak number.
///
/// Washed-out highlights and near-black shadows are skipped when the art has
/// enough chromatic pixels, so the tint keeps reading as the dot's own colour
/// instead of drifting to a pale grey.
pub fn token_average_color(token: &BakedDotToken) -> Color {
    // (r, g, b, count) over every visible pixel, then over the chromatic ones.
    let mut all = (0u64, 0u64, 0u64, 0u64);
    let mut vivid = (0u64, 0u64, 0u64, 0u64);
    for px in token.rgba.as_chunks::<4>().0 {
        if px[3] < 8 {
            continue;
        }
        let (r, g, b) = (px[0] as u64, px[1] as u64, px[2] as u64);
        all = (all.0 + r, all.1 + g, all.2 + b, all.3 + 1);
        let high = r.max(g).max(b);
        let low = r.min(g).min(b);
        if high >= 40 && high - low >= 40 {
            vivid = (vivid.0 + r, vivid.1 + g, vivid.2 + b, vivid.3 + 1);
        }
    }
    let (r, g, b, n) = if vivid.3 > 0 { vivid } else { all };
    if n == 0 {
        return Color::srgb(0.95, 0.95, 0.6);
    }
    let channel = |v: u64| v as f32 / n as f32 / 255.0;
    Color::srgb(channel(r), channel(g), channel(b))
}

/// Plain yellow pellet when no token is baked for this level.
pub fn solid_pellet_material(materials: &mut Assets<ColorMaterial>) -> Handle<ColorMaterial> {
    materials.add(ColorMaterial::from_color(Color::srgb(0.95, 0.95, 0.6)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn token(rgba: &'static [u8]) -> BakedDotToken {
        BakedDotToken {
            path: "test",
            width: 2,
            height: 1,
            rgba,
        }
    }

    #[test]
    fn average_color_skips_white_highlights_and_dark_shadows() {
        // cyan pixel, a white highlight, a near-black shadow, one transparent pixel
        let rgba: &[u8] = &[
            80, 200, 220, 255, 255, 255, 255, 255, 4, 4, 6, 255, 0, 0, 0, 0,
        ];
        let color = token_average_color(&token(rgba)).to_srgba();
        assert!((color.red - 80.0 / 255.0).abs() < 0.01, "{color:?}");
        assert!((color.green - 200.0 / 255.0).abs() < 0.01, "{color:?}");
        assert!((color.blue - 220.0 / 255.0).abs() < 0.01, "{color:?}");
    }

    #[test]
    fn average_color_keeps_grey_art_visible() {
        let rgba: &[u8] = &[200, 200, 200, 255, 220, 220, 220, 255];
        let color = token_average_color(&token(rgba)).to_srgba();
        assert!(
            color.red > 0.8 && color.green > 0.8 && color.blue > 0.8,
            "{color:?}"
        );
    }
}
