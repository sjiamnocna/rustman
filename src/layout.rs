//! Window fit, grid→world, and decorative border brick placement.

use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use rustman::map::GameMap;

use crate::constants::{HUD_TOP_RESERVE, REF_TILE};
use crate::resources::{BoardLayout, GameRes};

pub fn compute_tile_for_window(window: &Window, map_w: usize, map_h: usize) -> f32 {
    let vw = window.resolution.width().max(1.0);
    let vh = (window.resolution.height() - HUD_TOP_RESERVE).max(64.0);
    let wf = map_w as f32;
    let hf = map_h as f32;
    (vw / wf).min(vh / hf).max(2.0)
}

pub fn grid_to_world(x: i32, y: i32, w: usize, h: usize, tile: f32) -> Vec2 {
    let wf = w as f32;
    let hf = h as f32;
    let px = (x as f32 - wf * 0.5 + 0.5) * tile;
    let py = -(y as f32 - hf * 0.5 + 0.5) * tile;
    Vec2::new(px, py)
}

/// Border bricks only where the playfield edge is **not** already a wall.
pub fn border_bricks_exposed(map: &GameMap) -> Vec<(i32, i32)> {
    let wi = map.width as i32;
    let hi = map.height as i32;
    let mut out = Vec::with_capacity((map.width + 2) * 2 + map.height * 2);
    for x in -1..=wi {
        let (ix, iy) = border_inner_neighbor(wi, hi, x, -1);
        if !map.is_wall(ix, iy) {
            out.push((x, -1));
        }
        let (ix, iy) = border_inner_neighbor(wi, hi, x, hi);
        if !map.is_wall(ix, iy) {
            out.push((x, hi));
        }
    }
    for y in 0..hi {
        let (ix, iy) = border_inner_neighbor(wi, hi, -1, y);
        if !map.is_wall(ix, iy) {
            out.push((-1, y));
        }
        let (ix, iy) = border_inner_neighbor(wi, hi, wi, y);
        if !map.is_wall(ix, iy) {
            out.push((wi, y));
        }
    }
    out
}

fn border_inner_neighbor(wi: i32, hi: i32, bx: i32, by: i32) -> (i32, i32) {
    if bx < 0 {
        (0, by.clamp(0, hi - 1))
    } else if bx >= wi {
        (wi - 1, by.clamp(0, hi - 1))
    } else if by < 0 {
        (bx.clamp(0, wi - 1), 0)
    } else {
        (bx.clamp(0, wi - 1), hi - 1)
    }
}

pub fn layout_scale(tile: f32) -> Vec3 {
    Vec3::splat(tile / REF_TILE)
}

pub fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn update_board_layout(
    windows: Query<&Window, With<PrimaryWindow>>,
    game: Res<GameRes>,
    mut layout: ResMut<BoardLayout>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let w = game.0.current_map.width;
    let h = game.0.current_map.height;
    let tile = compute_tile_for_window(window, w, h);
    if (layout.tile - tile).abs() > f32::EPSILON {
        layout.tile = tile;
    }
}
