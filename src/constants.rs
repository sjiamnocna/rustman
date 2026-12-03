//! Authoring-scale mesh sizes and animation tunables (`REF_TILE` world units).

use std::f32::consts::PI;

/// Rough maximum updates per second when the window is **not** focused.
pub mod settings {
    pub const TARGET_FPS: f32 = 30.0;
}

/// Mesh sizes are authored as if one cell = this many world units.
pub const REF_TILE: f32 = 20.0;
/// Grid simulation step (seconds).
pub const TICK_SECS: f32 = 0.31;
/// Small top margin when fitting the maze; the status bar is UI overlay.
pub const HUD_TOP_RESERVE: f32 = 16.0;

pub const PACMAN_MESH_RADIUS: f32 = REF_TILE * 0.35;
pub const PACMAN_MOUTH_SWING_RAD: f32 = 22.0 * (PI / 180.0);
pub const PACMAN_MOUTH_CENTER_RAD: f32 = 30.0 * (PI / 180.0);
pub const PACMAN_CHEW_HZ: f32 = 7.0;
pub const PACMAN_ARC_RESOLUTION: u32 = 28;
pub const PACMAN_MOUTH_CLOSED_RAD: f32 = 0.11;
pub const PACMAN_MOUTH_QUANT: f32 = 0.04;

pub const DOT_PELLET_SIZE: f32 = REF_TILE * 0.2;
pub const DOT_TOKEN_SIZE: f32 = REF_TILE * 0.55;

pub const MONSTER_BODY_SIZE: f32 = REF_TILE * 0.72;
pub const MONSTER_MOUTH_SWEEP_HZ: f32 = 7.0;
pub const MONSTER_MOUTH_INSET_FRAC: f32 = 0.88;
pub const MONSTER_TOP_CORNER_R: f32 = REF_TILE * 0.1;
pub const MONSTER_BODY_TOP_ARC_SEGMENTS: u32 = 10;
