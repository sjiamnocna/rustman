//! Bevy ECS components for the rendered board.

use bevy::prelude::*;
use rustman::gameplay::FinishedStreak;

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

/// One lit cell of the bolt that runs along a finished streak.
///
/// The bolt crosses the run from the first dot eaten to the last, lights each cell
/// as it arrives, strikes the number's cell, and then drains back into it.
#[derive(Component)]
pub struct StreakTrail {
    /// `Time::elapsed_secs_f64` when the bolt was spawned.
    ///
    /// `f64`, not `f32`: this is an absolute clock reading, and `f32` seconds lose
    /// a millisecond of resolution per hour of uptime, which the bolt would show as
    /// stepping. Ages are computed in `f64` and only then narrowed.
    pub spawned_at: f64,
    /// Position in the run: `0` is the first dot eaten.
    pub index: usize,
    /// Cells in the run; the bolt crosses them all.
    pub cells: usize,
    /// Seconds the bolt takes to cross the whole run, and to drain back into the
    /// number afterwards.
    pub sweep: f32,
    pub drain: f32,
}

/// The pick-up number dropped on the last dot of a long run.
///
/// It is spawned grey and empty when the bolt starts, charges with it, and only
/// becomes a real number — the reward on the board — when the bolt lands.
#[derive(Component)]
pub struct StreakNumber {
    /// The run it belongs to: the reward is dropped from it when the bolt lands.
    pub run: FinishedStreak,
    /// `Time::elapsed_secs_f64` when the bolt was spawned, and how long it runs.
    pub spawned_at: f64,
    pub sweep: f32,
    /// Whether the bolt has landed: the number is on the board from then on.
    pub armed: bool,
    /// The colour the glyph takes once the bolt lands.
    pub tint: Color,
}

/// The coloured copy of the number's glyph; grey until the bolt lands.
#[derive(Component)]
pub struct StreakNumberFill;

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
