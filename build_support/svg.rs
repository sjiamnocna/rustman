//! Rasterize SVG tokens to straight RGBA at bake time (`resvg`).

use std::{fs, path::Path};

use resvg::{tiny_skia, usvg};

use super::MAX_TOKEN_EDGE;

pub fn rasterize_svg(path: &Path) -> Result<(u32, u32, Vec<u8>), String> {
    let data = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let opt = usvg::Options {
        resources_dir: path.parent().map(|p| p.to_path_buf()),
        ..usvg::Options::default()
    };

    let tree = usvg::Tree::from_data(&data, &opt, &usvg::Resolvers::default())
        .map_err(|e| format!("{}: SVG parse failed: {e}", path.display()))?;

    let tw = tree.size().width();
    let th = tree.size().height();
    if tw <= 0.0 || th <= 0.0 {
        return Err(format!("{}: SVG has empty size", path.display()));
    }

    // Render at token edge so quality stays sharp before the alpha-margin pad.
    let scale = (MAX_TOKEN_EDGE as f32) / tw.max(th);
    let w = (tw * scale).round().max(1.0) as u32;
    let h = (th * scale).round().max(1.0) as u32;

    let mut pixmap = tiny_skia::Pixmap::new(w, h)
        .ok_or_else(|| format!("{}: cannot allocate {w}x{h} pixmap", path.display()))?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );

    Ok((w, h, unpremultiply(pixmap.data())))
}

/// `tiny_skia` output is premultiplied; Bevy textures expect straight alpha.
fn unpremultiply(premul: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(premul.len());
    for &[r, g, b, a] in premul.as_chunks::<4>().0 {
        if a == 0 {
            out.extend_from_slice(&[0, 0, 0, 0]);
        } else if a == 255 {
            out.extend_from_slice(&[r, g, b, a]);
        } else {
            let af = a as u32;
            out.push(((r as u32 * 255) / af) as u8);
            out.push(((g as u32 * 255) / af) as u8);
            out.push(((b as u32 * 255) / af) as u8);
            out.push(a);
        }
    }
    out
}
