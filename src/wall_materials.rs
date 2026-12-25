//! Procedural wall `Image` + `ColorMaterial` from map `material` metadata (`classic`, `bricks`, `purpledots`).

use bevy::asset::RenderAssetUsages;
use bevy::image::{Image, ImageSampler};
use bevy::prelude::{Assets, Color, ColorMaterial, Handle, default};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

const TEX: usize = 64;

#[inline]
fn pack(r: f32, g: f32, b: f32) -> [u8; 4] {
    [
        (r.clamp(0.0, 1.0) * 255.0) as u8,
        (g.clamp(0.0, 1.0) * 255.0) as u8,
        (b.clamp(0.0, 1.0) * 255.0) as u8,
        255,
    ]
}

fn put(buf: &mut [u8], w: usize, x: usize, y: usize, c: [u8; 4]) {
    if x >= w || y >= w {
        return;
    }
    let i = (y * w + x) * 4;
    buf[i..i + 4].copy_from_slice(&c);
}

fn make_image(buf: Vec<u8>) -> Image {
    let mut img = Image::new(
        Extent3d {
            width: TEX as u32,
            height: TEX as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        buf,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    img.sampler = ImageSampler::nearest();
    img
}

fn buf_classic() -> Vec<u8> {
    let w = TEX;
    let mut data = vec![0u8; w * w * 4];
    let base = pack(0.44, 0.44, 0.48);
    let border = pack(0.11, 0.13, 0.17);
    let line = pack(0.58, 0.58, 0.62);
    let dot = pack(0.74, 0.74, 0.78);

    for y in 0..w {
        for x in 0..w {
            let edge = x.min(w - 1 - x).min(y.min(w - 1 - y));
            let mut c = base;
            if edge < 4 {
                c = border;
            } else {
                if y % 17 < 2 {
                    c = line;
                }
                if x % 19 < 2 {
                    c = line;
                }
                if ((x * 13) ^ (y * 29)) % 101 < 3 {
                    c = dot;
                }
            }
            put(&mut data, w, x, y, c);
        }
    }
    data
}

fn buf_bricks() -> Vec<u8> {
    let w = TEX;
    let mut data = vec![0u8; w * w * 4];
    let mortar = pack(0.22, 0.14, 0.1);
    let brick_a = pack(0.72, 0.38, 0.18);
    let brick_b = pack(0.52, 0.28, 0.14);
    let hi = pack(0.82, 0.48, 0.22);

    let bh = 14usize;
    let bw = 22usize;
    for y in 0..w {
        for x in 0..w {
            let row = y / bh;
            let ox = if row % 2 == 1 { bw / 2 } else { 0 };
            let mut lx = x + ox;
            lx %= bw * 2;
            let col = lx / bw;
            let bx = lx % bw;
            let by = y % bh;
            let mut c = if col.is_multiple_of(2) {
                brick_a
            } else {
                brick_b
            };
            if bx == 0 || bx == bw - 1 || by == 0 || by == bh - 1 {
                c = mortar;
            }
            if bx > 3 && bx < bw - 3 && by > 2 && by < bh - 2 && ((x + y) % 11 == 0) {
                c = hi;
            }
            put(&mut data, w, x, y, c);
        }
    }
    data
}

fn buf_purple_dots() -> Vec<u8> {
    let w = TEX;
    let mut data = vec![0u8; w * w * 4];
    let fill = pack(0.48, 0.18, 0.58);
    let border = pack(0.22, 0.06, 0.28);
    let pink = pack(0.92, 0.45, 0.78);

    for y in 0..w {
        for x in 0..w {
            let edge = x.min(w - 1 - x).min(y.min(w - 1 - y));
            let mut c = fill;
            if edge < 4 {
                c = border;
            } else if ((x * 47 + y * 19) % 127) < 9 {
                c = pink;
            } else if ((x * 91 + y * 73) % 163) < 5 {
                c = pack(0.75, 0.28, 0.62);
            }
            put(&mut data, w, x, y, c);
        }
    }
    data
}

fn pattern_buffer(material_key: &str) -> Vec<u8> {
    let key = material_key.trim();
    if key.eq_ignore_ascii_case("bricks") {
        return buf_bricks();
    }
    if key.eq_ignore_ascii_case("purpledots")
        || key.eq_ignore_ascii_case("purple_dots")
        || key.eq_ignore_ascii_case("purple-dots")
    {
        return buf_purple_dots();
    }
    buf_classic()
}

fn material_image(material_key: &str) -> Image {
    make_image(pattern_buffer(material_key))
}

/// Most frequent opaque pixel color of the level's wall pattern (sRGB), used as
/// the solid status-bar background.
pub fn dominant_pattern_color(material_key: &str) -> Color {
    let buf = pattern_buffer(material_key);
    let mut counts: std::collections::HashMap<[u8; 3], u32> = std::collections::HashMap::new();
    for &[r, g, b, a] in buf.as_chunks::<4>().0 {
        if a == 255 {
            *counts.entry([r, g, b]).or_default() += 1;
        }
    }
    let (rgb, _) = counts
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .unwrap_or(([0, 0, 0], 0));
    Color::srgb(
        rgb[0] as f32 / 255.0,
        rgb[1] as f32 / 255.0,
        rgb[2] as f32 / 255.0,
    )
}

/// Contrasting gray for status-bar text on a `bg` of the level's dominant color:
/// light gray on dark backgrounds, dark gray on light ones.
pub fn contrasting_text_gray(bg: Color) -> Color {
    let c = bg.to_srgba();
    let luminance = 0.2126 * c.red + 0.7152 * c.green + 0.0722 * c.blue;
    let g = if luminance > 0.45 { 0.12 } else { 0.92 };
    Color::srgb(g, g, g)
}

/// Builds a textured `ColorMaterial` for walls and matching border bricks for this map style.
/// Returns `(material, image)` so callers can drop both on board rebuild.
pub fn wall_material_handle(
    material_key: &str,
    images: &mut Assets<Image>,
    materials: &mut Assets<ColorMaterial>,
) -> (Handle<ColorMaterial>, Handle<Image>) {
    let image = images.add(material_image(material_key));
    let material = materials.add(ColorMaterial {
        color: Color::WHITE,
        texture: Some(image.clone()),
        ..default()
    });
    (material, image)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgb(c: Color) -> (u8, u8, u8) {
        let s = c.to_srgba();
        (
            (s.red * 255.0).round() as u8,
            (s.green * 255.0).round() as u8,
            (s.blue * 255.0).round() as u8,
        )
    }

    fn packed(c: [u8; 4]) -> (u8, u8, u8) {
        (c[0], c[1], c[2])
    }

    #[test]
    fn dominant_color_matches_pattern_fill() {
        // classic: gray base (0.44, 0.44, 0.48)
        assert_eq!(
            rgb(dominant_pattern_color("classic")),
            packed(pack(0.44, 0.44, 0.48))
        );
        // bricks: the more frequent brick tone wins (a or b, mortar loses)
        let bricks = rgb(dominant_pattern_color("bricks"));
        assert!(
            bricks == packed(pack(0.72, 0.38, 0.18)) || bricks == packed(pack(0.52, 0.28, 0.14))
        );
        // purpledots: purple fill (0.48, 0.18, 0.58)
        assert_eq!(
            rgb(dominant_pattern_color("purpledots")),
            packed(pack(0.48, 0.18, 0.58))
        );
    }

    #[test]
    fn dominant_color_is_opaque_solid() {
        for key in ["classic", "bricks", "purpledots", "unknown"] {
            assert_eq!(dominant_pattern_color(key).to_srgba().alpha, 1.0);
        }
    }

    #[test]
    fn text_gray_contrasts_with_background() {
        let dark = contrasting_text_gray(dominant_pattern_color("purpledots"));
        let light = contrasting_text_gray(Color::srgb(0.9, 0.9, 0.9));
        assert!(dark.to_srgba().red > 0.5, "dark bg needs light text");
        assert!(light.to_srgba().red < 0.5, "light bg needs dark text");
    }
}
