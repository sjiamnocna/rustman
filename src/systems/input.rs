use bevy::input::ButtonState;
use bevy::input::keyboard::KeyboardInput;
use bevy::prelude::*;
use rustman::gameplay::Game;
use rustman::movement::Direction;
use rustman::scoreboard::{
    MAX_NAME_LEN, last_name_path, load_last_name, load_scores, record_score, sanitize_name,
    save_last_name, save_scores, scores_path,
};

use crate::board::rebuild_board;
use crate::components::BoardEntity;
use crate::resources::{
    BoardAssets, BoardLayout, GameRes, LevelPauseTicks, PacmanMouthCache, PlayerMotion,
    ScoreboardFlow, ScoreboardPhase,
};

#[allow(clippy::too_many_arguments)]
fn restart_session(
    game: &mut GameRes,
    pause: &mut LevelPauseTicks,
    flow: &mut ScoreboardFlow,
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    materials: &mut ResMut<Assets<ColorMaterial>>,
    images: &mut ResMut<Assets<Image>>,
    board_assets: &mut BoardAssets,
    layout: &BoardLayout,
    motion: &mut PlayerMotion,
    mouth_cache: &mut PacmanMouthCache,
    q_board: &Query<Entity, With<BoardEntity>>,
) {
    flow.phase = ScoreboardPhase::Hidden;
    flow.name_buf.clear();
    flow.saved = false;
    game.0.reset_session();
    pause.0 = 0;
    rebuild_board(
        commands,
        meshes,
        materials,
        images,
        board_assets,
        &game.0,
        layout.tile,
        q_board,
        motion,
        mouth_cache,
    );
}

/// Save the current run to `scores.csv` (highest score per name) and remember
/// the name for next time on this device.
fn save_score(game: &Game, flow: &mut ScoreboardFlow) {
    let sanitized = sanitize_name(&flow.name_buf);
    let name = if sanitized.is_empty() {
        "PLAYER".to_string()
    } else {
        sanitized
    };
    let mut entries = load_scores(&scores_path());
    record_score(&mut entries, &name, game.score);
    let _ = save_scores(&scores_path(), &entries);
    let _ = save_last_name(&last_name_path(), &name);
    flow.entries = entries;
    flow.name_buf = name;
    flow.saved = true;
}

/// Open the scoreboard in "really start a new game?" mode (manual F2 during play).
fn open_confirm_restart(flow: &mut ScoreboardFlow) {
    flow.phase = ScoreboardPhase::ConfirmRestart;
    flow.name_buf = load_last_name(&last_name_path());
    flow.entries = load_scores(&scores_path());
    flow.saved = false;
}

/// Accept any Unicode letter/digit (so "Janča" works), uppercased the Unicode
/// way (č → Č); length is counted in characters, not bytes.
fn push_name_char(flow: &mut ScoreboardFlow, c: char) {
    if !(c.is_alphanumeric() || c == '-' || c == '_' || c == ' ') {
        return;
    }
    for up in c.to_uppercase() {
        if flow.name_buf.chars().count() >= MAX_NAME_LEN {
            break;
        }
        flow.name_buf.push(up);
    }
}

pub fn keyboard_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut key_events: MessageReader<KeyboardInput>,
    mut game: ResMut<GameRes>,
    mut pause: ResMut<LevelPauseTicks>,
    mut flow: ResMut<ScoreboardFlow>,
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
    let mut pressed_keys: Vec<KeyCode> = Vec::new();
    let mut pressed_chars: Vec<char> = Vec::new();
    for ev in key_events.read() {
        if ev.state != ButtonState::Pressed || ev.repeat {
            continue;
        }
        pressed_keys.push(ev.key_code);
        if let Some(t) = &ev.text {
            pressed_chars.extend(t.chars());
        }
    }

    let ended = game.0.game_over || game.0.won;

    // Game over (not won): scoreboard flow — name entry, then top scores.
    // F2 starts a new game immediately at any point of it.
    if game.0.game_over && !game.0.won {
        match flow.phase {
            ScoreboardPhase::EnterName => {
                for key in &pressed_keys {
                    match *key {
                        Enter => {
                            save_score(&game.0, &mut flow);
                            flow.phase = ScoreboardPhase::Scores;
                        }
                        F2 => {
                            restart_session(
                                &mut game,
                                &mut pause,
                                &mut flow,
                                &mut commands,
                                &mut meshes,
                                &mut materials,
                                &mut images,
                                &mut board_assets,
                                &layout,
                                &mut motion,
                                &mut mouth_cache,
                                &q_board,
                            );
                            return;
                        }
                        Backspace => {
                            flow.name_buf.pop();
                        }
                        _ => {}
                    }
                }
                for c in pressed_chars {
                    push_name_char(&mut flow, c);
                }
                return;
            }
            ScoreboardPhase::Scores => {
                let again = pressed_keys.iter().any(|k| {
                    matches!(k, F2 | Enter | ArrowUp | ArrowDown | ArrowLeft | ArrowRight)
                });
                if again {
                    restart_session(
                        &mut game,
                        &mut pause,
                        &mut flow,
                        &mut commands,
                        &mut meshes,
                        &mut materials,
                        &mut images,
                        &mut board_assets,
                        &layout,
                        &mut motion,
                        &mut mouth_cache,
                        &q_board,
                    );
                }
                return;
            }
            _ => return,
        }
    }

    // Manual F2 during play: open the scoreboard with "Really start a new
    // game?" — F2 again saves the score and starts a new game, ESC continues.
    if flow.phase == ScoreboardPhase::ConfirmRestart {
        for key in &pressed_keys {
            match *key {
                F2 => {
                    if !flow.saved {
                        save_score(&game.0, &mut flow);
                    }
                    restart_session(
                        &mut game,
                        &mut pause,
                        &mut flow,
                        &mut commands,
                        &mut meshes,
                        &mut materials,
                        &mut images,
                        &mut board_assets,
                        &layout,
                        &mut motion,
                        &mut mouth_cache,
                        &q_board,
                    );
                    return;
                }
                Enter => {
                    if !flow.saved {
                        save_score(&game.0, &mut flow);
                    }
                }
                Escape | KeyN => {
                    flow.phase = ScoreboardPhase::Hidden;
                    flow.name_buf.clear();
                    return;
                }
                Backspace => {
                    flow.name_buf.pop();
                }
                _ => {}
            }
        }
        for c in pressed_chars {
            push_name_char(&mut flow, c);
        }
        return;
    }

    if ended {
        let quick_restart = keys.just_pressed(Enter)
            || keys.just_pressed(F2)
            || keys.just_pressed(ArrowUp)
            || keys.just_pressed(ArrowDown)
            || keys.just_pressed(ArrowLeft)
            || keys.just_pressed(ArrowRight);
        if quick_restart {
            restart_session(
                &mut game,
                &mut pause,
                &mut flow,
                &mut commands,
                &mut meshes,
                &mut materials,
                &mut images,
                &mut board_assets,
                &layout,
                &mut motion,
                &mut mouth_cache,
                &q_board,
            );
        }
        return;
    }

    if keys.just_pressed(F2) {
        open_confirm_restart(&mut flow);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn flow_with(buf: &str) -> ScoreboardFlow {
        ScoreboardFlow {
            name_buf: buf.to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn name_entry_accepts_czech_chars_and_uppercases_them() {
        let mut flow = flow_with("");
        for c in "Janča".chars() {
            push_name_char(&mut flow, c);
        }
        assert_eq!(flow.name_buf, "JANČA");
    }

    #[test]
    fn name_entry_counts_chars_not_bytes_and_still_blocks_comma() {
        let mut flow = flow_with("ččččččččččč"); // 11 chars, 22 bytes
        push_name_char(&mut flow, 'č'); // input is uppercased: č → Č
        assert_eq!(flow.name_buf, "čččččččččččČ"); // 12-char cap reached
        push_name_char(&mut flow, 'a');
        push_name_char(&mut flow, ',');
        assert_eq!(flow.name_buf, "čččččččččččČ");
    }
}
