//! Bevy resources for session wiring and board asset lifetime.

use bevy::prelude::*;
use rustman::gameplay::Game;
use rustman::scoreboard::ScoreEntry;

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
    /// Chew angle in radians, kept inside one turn instead of being recomputed
    /// from the absolute clock (see `update_pacman_mouth`).
    pub chew_phase: f32,
}

#[derive(Resource, Default)]
pub struct HudTextCache(pub String);

/// Last level index the status-bar colors were painted for (`usize::MAX` = never).
#[derive(Resource)]
pub struct HudStyleCache(pub usize);

impl Default for HudStyleCache {
    fn default() -> Self {
        Self(usize::MAX)
    }
}

/// Mesh/material/image handles owned by the current board; removed on rebuild.
#[derive(Resource, Default)]
pub struct BoardAssets {
    pub meshes: Vec<Handle<Mesh>>,
    pub materials: Vec<Handle<ColorMaterial>>,
    pub images: Vec<Handle<Image>>,
}

/// Which scoreboard screen is shown.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ScoreboardPhase {
    Hidden,
    /// Game over: typing the player name (prefilled with the last name on this device).
    EnterName,
    /// Top-scores list after the name was confirmed.
    Scores,
    /// Manual F2 during play: scoreboard + "Really start a new game?".
    /// F2 again saves the score and starts a new game; ESC continues playing.
    ConfirmRestart,
}

/// Scoreboard overlay flow: name entry → save to `scores.csv` → top scores.
#[derive(Resource)]
pub struct ScoreboardFlow {
    pub phase: ScoreboardPhase,
    pub name_buf: String,
    /// Scoreboard snapshot for display (loaded on open, updated on save).
    pub entries: Vec<ScoreEntry>,
    /// Whether the current run's score was already written to the CSV.
    pub saved: bool,
}

impl Default for ScoreboardFlow {
    fn default() -> Self {
        Self {
            phase: ScoreboardPhase::Hidden,
            name_buf: String::new(),
            entries: Vec::new(),
            saved: false,
        }
    }
}

/// Cached rendered text for the scoreboard overlay (rebuilt only on change).
#[derive(Resource, Default)]
pub struct ScoreboardTextCache(pub String);

/// Brick-texture assets for the scoreboard panel frame (created once).
#[derive(Resource, Default)]
pub struct BrickPanelAssets {
    pub material: Option<Handle<ColorMaterial>>,
    pub image: Option<Handle<Image>>,
}
