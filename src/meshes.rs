//! Procedural meshes for Pac-Man and monsters (authored in `REF_TILE` units).

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::math::primitives::CircularSector;
use bevy::mesh::{Indices, Mesh, Meshable};
use bevy::prelude::*;
use bevy::render::render_resource::PrimitiveTopology;
use rustman::movement::Direction;

use crate::constants::{
    MONSTER_BODY_SIZE, MONSTER_BODY_TOP_ARC_SEGMENTS, MONSTER_MOUTH_INSET_FRAC,
    MONSTER_TOP_CORNER_R, PACMAN_ARC_RESOLUTION, PACMAN_MESH_RADIUS, REF_TILE,
};

/// `CircularSector` mesh opens on −Y; rotate so the gap points in `direction` (grid / world).
pub fn mouth_rotation_z(direction: Direction) -> f32 {
    let move_angle = match direction {
        Direction::Right => 0.0,
        Direction::Up => FRAC_PI_2,
        Direction::Left => PI,
        Direction::Down => -FRAC_PI_2,
    };
    move_angle + FRAC_PI_2
}

/// Cell size and gap for the six mouth squares, chosen so the strip fits inside [`MONSTER_BODY_SIZE`].
pub fn monster_mouth_strip_dims() -> (f32, f32) {
    let inner = MONSTER_BODY_SIZE * MONSTER_MOUTH_INSET_FRAC;
    let g = (REF_TILE * 0.012).clamp(0.4, inner * 0.06);
    let cs = ((inner - 5.0 * g) / 6.0).max(REF_TILE * 0.06);
    (cs, g)
}

/// Local offsets for six mouth squares: one row along the **bottom** of the body, left to right.
pub fn monster_mouth_cell_local(idx: u8, cs: f32, g: f32) -> Vec2 {
    debug_assert!(idx < 6);
    let half_b = MONSTER_BODY_SIZE * 0.5;
    let y = -half_b + cs * 0.5 + MONSTER_BODY_SIZE * 0.035;
    let total_w = 6.0 * cs + 5.0 * g;
    let x0 = -total_w * 0.5 + cs * 0.5;
    let x = x0 + idx as f32 * (cs + g);
    Vec2::new(x, y)
}

pub fn pacman_mesh(mouth_open_rad: f32) -> Mesh {
    let fill = (TAU - mouth_open_rad.clamp(0.08, TAU * 0.95)).max(0.15);
    CircularSector::from_radians(PACMAN_MESH_RADIUS, fill)
        .mesh()
        .resolution(PACMAN_ARC_RESOLUTION)
        .build()
}

/// Sharp bottom corners; top-left and top-right rounded with radius `MONSTER_TOP_CORNER_R`.
pub fn monster_body_rounded_top_mesh() -> Mesh {
    let hw = MONSTER_BODY_SIZE * 0.5;
    let hh = MONSTER_BODY_SIZE * 0.5;
    let r = MONSTER_TOP_CORNER_R.min(hw * 0.42).min(hh * 0.42).max(1.0);
    let segs = MONSTER_BODY_TOP_ARC_SEGMENTS.max(3);

    let mut ring: Vec<Vec2> = Vec::new();
    ring.push(Vec2::new(-hw, -hh));
    ring.push(Vec2::new(hw, -hh));
    ring.push(Vec2::new(hw, hh - r));

    let ctr_tr = Vec2::new(hw - r, hh - r);
    for i in 1..=segs {
        let t = i as f32 / segs as f32 * FRAC_PI_2;
        ring.push(ctr_tr + r * Vec2::from_angle(t));
    }

    let ctr_tl = Vec2::new(-hw + r, hh - r);
    for i in 0..=segs {
        let t = FRAC_PI_2 + i as f32 / segs as f32 * FRAC_PI_2;
        ring.push(ctr_tl + r * Vec2::from_angle(t));
    }

    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(ring.len() + 1);
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(ring.len() + 1);
    let mut uvs: Vec<[f32; 2]> = Vec::with_capacity(ring.len() + 1);

    positions.push([0.0, 0.0, 0.0]);
    normals.push([0.0, 0.0, 1.0]);
    uvs.push([0.5, 0.5]);

    let denom = (hw.max(hh) * 2.0).max(1.0);
    for p in &ring {
        positions.push([p.x, p.y, 0.0]);
        normals.push([0.0, 0.0, 1.0]);
        uvs.push([
            (p.x / denom + 0.5).clamp(0.02, 0.98),
            (p.y / denom + 0.5).clamp(0.02, 0.98),
        ]);
    }

    let n = ring.len() as u32;
    let mut tri: Vec<u32> = Vec::with_capacity(ring.len() * 3);
    for i in 0..n {
        tri.extend_from_slice(&[0, 1 + i, 1 + (i + 1) % n]);
    }

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(tri))
}
