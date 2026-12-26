//! Bevy ECS components for the rendered board.

use bevy::prelude::*;

#[derive(Component, Clone, Copy)]
pub struct GridPos {
    pub x: i32,
    pub y: i32,
}

#[derive(Component)]
pub struct WallTile;

/// Decorative maze frame: same look as walls, not part of map collision.
#[derive(Component)]
pub struct BorderBrick;

#[derive(Component)]
pub struct DotTile;

#[derive(Component)]
pub struct PlayerSprite;

#[derive(Component)]
pub struct MonsterSprite;

/// One of six mouth pixels on the bottom edge of a monster: index 0 = left … 5 = right.
#[derive(Component, Clone, Copy)]
pub struct MonsterMouthCell(pub u8);

/// One gold cell of the trail left by a finished streak.
#[derive(Component)]
pub struct StreakTrail {
    /// `Time::elapsed_secs` when the trail was spawned.
    pub spawned_at: f32,
    /// Extra delay for this cell, so the line draws from start to end.
    pub delay: f32,
    /// Id of the run's number; the trail fades out once that number is gone.
    pub streak: u32,
    /// Cells between this one and the number: `0` is the cell under the number,
    /// `cells - 1` the first dot of the run.
    pub from_end: usize,
    /// Cells in the run. The number is worth one point per cell and loses one
    /// every few ticks, so the tint shortens by one cell per lost point.
    pub cells: usize,
    /// How much of this cell's tint is still owed (0..1); it follows the
    /// number's countdown and freezes once the number is gone.
    pub share: f32,
    /// Trail-local age at which the fade-out started, when the number went away
    /// before the trail had shrunk to nothing.
    pub fade_out_at: Option<f32>,
}

/// The pick-up number dropped on the last dot of a long run.
#[derive(Component)]
pub struct StreakNumber {
    pub x: i32,
    pub y: i32,
}

#[derive(Component)]
pub struct BoardEntity;

#[derive(Component)]
pub struct MainCamera;

/// Top screen-space status bar (lives, score, hints).
#[derive(Component)]
pub struct GameStatusBar;

/// Any entity of the scoreboard overlay (tagged for bulk despawn).
#[derive(Component)]
pub struct ScoreboardUi;
