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

#[derive(Component)]
pub struct BoardEntity;

#[derive(Component)]
pub struct MainCamera;

/// Top screen-space status bar (lives, score, hints).
#[derive(Component)]
pub struct GameStatusBar;

/// Any entity of the F2 restart prompt window (tagged for bulk despawn).
#[derive(Component)]
pub struct PromptUi;

/// Any entity of the game-over scoreboard overlay (tagged for bulk despawn).
#[derive(Component)]
pub struct ScoreboardUi;
