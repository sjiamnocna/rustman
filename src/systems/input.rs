use bevy::prelude::*;
use rustman::movement::Direction;

use crate::board::rebuild_board;
use crate::components::BoardEntity;
use crate::resources::{
    BoardAssets, BoardLayout, GameRes, LevelPauseTicks, PacmanMouthCache, PlayerMotion,
    RestartConfirmPending,
};

pub fn keyboard_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut game: ResMut<GameRes>,
    mut pause: ResMut<LevelPauseTicks>,
    mut restart_prompt: ResMut<RestartConfirmPending>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut board_assets: ResMut<BoardAssets>,
    mut mouth_cache: ResMut<PacmanMouthCache>,
    layout: Res<BoardLayout>,
    mut motion: ResMut<PlayerMotion>,
    q_board: Query<Entity, With<BoardEntity>>,
) {
    use KeyCode::*;

    let ended = game.0.game_over || game.0.won;

    if ended {
        let quick_restart = keys.just_pressed(Enter)
            || keys.just_pressed(ArrowUp)
            || keys.just_pressed(ArrowDown)
            || keys.just_pressed(ArrowLeft)
            || keys.just_pressed(ArrowRight);
        if quick_restart {
            restart_prompt.0 = false;
            game.0.reset_session();
            pause.0 = 0;
            rebuild_board(
                &mut commands,
                &mut meshes,
                &mut materials,
                &mut images,
                &mut board_assets,
                &game.0,
                layout.tile,
                &q_board,
                &mut motion,
                &mut mouth_cache,
            );
            return;
        }
    }

    if restart_prompt.0 {
        if keys.just_pressed(KeyY) || keys.just_pressed(F2) {
            restart_prompt.0 = false;
            game.0.reset_session();
            pause.0 = 0;
            rebuild_board(
                &mut commands,
                &mut meshes,
                &mut materials,
                &mut images,
                &mut board_assets,
                &game.0,
                layout.tile,
                &q_board,
                &mut motion,
                &mut mouth_cache,
            );
            return;
        }
        if keys.just_pressed(Escape) || keys.just_pressed(KeyN) {
            restart_prompt.0 = false;
            return;
        }
        return;
    }

    if keys.just_pressed(F2) {
        restart_prompt.0 = true;
        return;
    }

    if ended {
        return;
    }

    let mut tap = None;
    if keys.just_pressed(KeyW) || keys.just_pressed(ArrowUp) {
        tap = Some(Direction::Up);
    }
    if keys.just_pressed(KeyS) || keys.just_pressed(ArrowDown) {
        tap = Some(Direction::Down);
    }
    if keys.just_pressed(KeyA) || keys.just_pressed(ArrowLeft) {
        tap = Some(Direction::Left);
    }
    if keys.just_pressed(KeyD) || keys.just_pressed(ArrowRight) {
        tap = Some(Direction::Right);
    }
    if let Some(d) = tap {
        game.0.player.set_direction(d);
    } else {
        let held = [
            (keys.pressed(KeyW) || keys.pressed(ArrowUp), Direction::Up),
            (
                keys.pressed(KeyS) || keys.pressed(ArrowDown),
                Direction::Down,
            ),
            (
                keys.pressed(KeyA) || keys.pressed(ArrowLeft),
                Direction::Left,
            ),
            (
                keys.pressed(KeyD) || keys.pressed(ArrowRight),
                Direction::Right,
            ),
        ];
        let desired = game.0.player.desired;
        if !held.iter().any(|&(p, d)| p && d == desired)
            && let Some(&(_, d)) = held.iter().rev().find(|(p, _)| *p)
        {
            game.0.player.set_direction(d);
        }
    }
    if keys.just_pressed(KeyQ) {
        game.0.game_over = true;
    }
}
