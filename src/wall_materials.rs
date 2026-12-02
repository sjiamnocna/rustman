//! Procedural wall `Image` + `ColorMaterial` from map `material` metadata (`classic`, `bricks`, `purpledots`).

use bevy::asset::RenderAssetUsages;
use bevy::image::{BevyDefault, Image, ImageSampler};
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
        TextureFormat::bevy_default(),
        RenderAssetUsages::default(),
    );
    img.sampler = ImageSampler::nearest();
    img
}

fn tex_classic() -> Image {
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
    make_image(data)
}

fn tex_bricks() -> Image {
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
    make_image(data)
}

fn tex_purple_dots() -> Image {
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
    make_image(data)
}

fn material_image(material_key: &str) -> Image {
    let key = material_key.trim();
    if key.eq_ignore_ascii_case("bricks") {
        return tex_bricks();
    }
    if key.eq_ignore_ascii_case("purpledots")
        || key.eq_ignore_ascii_case("purple_dots")
        || key.eq_ignore_ascii_case("purple-dots")
    {
        return tex_purple_dots();
    }
    tex_classic()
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
