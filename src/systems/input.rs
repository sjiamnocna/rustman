use bevy::input::ButtonState;
use bevy::input::keyboard::KeyboardInput;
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
    mut key_events: MessageReader<KeyboardInput>,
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

    // Collect this frame's key presses once. Reading raw events (not just
    // `just_pressed`) keeps every arrow pressed within a single frame, in
    // press order — rapid taps no longer collapse into one.
    let pressed_keys: Vec<KeyCode> = key_events
        .read()
        .filter(|ev| ev.state == ButtonState::Pressed && !ev.repeat)
        .map(|ev| ev.key_code)
        .collect();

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

    // Input is sampled every frame (not only on move ticks). Each tap queues a
    // turn that `move_on_map` keeps trying until the corridor opens.
    // Held keys must not overwrite a queued tap (otherwise a quick arrow
    // while still holding the previous key is lost before the next grid step).
    let mut tapped = false;
    for key in &pressed_keys {
        let d = match *key {
            KeyW | ArrowUp => Some(Direction::Up),
            KeyS | ArrowDown => Some(Direction::Down),
            KeyA | ArrowLeft => Some(Direction::Left),
            KeyD | ArrowRight => Some(Direction::Right),
            _ => None,
        };
        if let Some(d) = d {
            game.0.player.set_direction(d);
            tapped = true;
        }
    }
    if !tapped {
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
        let player = &game.0.player;
        let pending_turn = player.desired != player.direction;
        let pending_still_held = held.iter().any(|&(p, d)| p && d == player.desired);
        // Follow holds only when there is no outstanding tap-turn to honor.
        let allow_hold = !pending_turn || pending_still_held;
        if allow_hold && let Some(&(_, d)) = held.iter().rev().find(|(p, _)| *p) {
            game.0.player.set_direction(d);
        }
    }
    if keys.just_pressed(KeyQ) {
        game.0.game_over = true;
    }
}
