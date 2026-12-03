//! Bevy resources for session wiring and board asset lifetime.

use bevy::prelude::*;
use rustman::gameplay::Game;

#[derive(Resource)]
pub struct BoardLayout {
    pub tile: f32,
}

/// Grid endpoints for the current slide; `progress` 0..1 for smooth motion.
#[derive(Resource)]
pub struct PlayerMotion {
    pub from: (i32, i32),
    pub to: (i32, i32),
    pub progress: f32,
    /// Dot at this cell was eaten when entering `to`; keep sprite until arrival.
    pub pending_dot_hide: Option<(i32, i32)>,
}

#[derive(Resource)]
pub struct GameRes(pub Game);

#[derive(Resource, Default)]
pub struct LevelPauseTicks(pub u8);

#[derive(Resource)]
pub struct BoardView {
    pub player: Entity,
    pub monsters: Vec<Entity>,
}

#[derive(Resource)]
pub struct StatusHudRoot(pub Entity);

/// Shared white/black materials for monster mouth pixels.
#[derive(Resource)]
pub struct MonsterMouthPalette {
    pub lit: Handle<ColorMaterial>,
    pub dim: Handle<ColorMaterial>,
    pub last_lit: u8,
}

#[derive(Resource, Default)]
pub struct PacmanMouthCache {
    pub last_quant: Option<i32>,
}

#[derive(Resource, Default)]
pub struct HudTextCache(pub String);

/// Mesh/material/image handles owned by the current board; removed on rebuild.
#[derive(Resource, Default)]
pub struct BoardAssets {
    pub meshes: Vec<Handle<Mesh>>,
    pub materials: Vec<Handle<ColorMaterial>>,
    pub images: Vec<Handle<Image>>,
}

/// F2: first press asks to restart; second F2 or Y confirms; Esc/N cancels.
#[derive(Resource, Default)]
pub struct RestartConfirmPending(pub bool);
