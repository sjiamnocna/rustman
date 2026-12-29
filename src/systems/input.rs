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

/// Bank the run once, under the name the player last used on this device.
///
/// Quitting (Q) and winning both end the session without the name-entry panel,
/// so they save here instead of losing the score.
fn finish_run(game: &Game, flow: &mut ScoreboardFlow) {
    if flow.saved {
        return;
    }
    if flow.name_buf.is_empty() {
        flow.name_buf = load_last_name(&last_name_path());
    }
    save_score(game, flow);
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
    mut exit: MessageWriter<AppExit>,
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
            // Winning ends the run without the name panel, so bank the score
            // before the new session resets it.
            finish_run(&game.0, &mut flow);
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
        // Q quits: bank the run first, then close the app.
        finish_run(&game.0, &mut flow);
        exit.write(AppExit::Success);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::input::keyboard::Key;
    use rustman::scoreboard::ScoreEntry;

    fn flow_with(buf: &str) -> ScoreboardFlow {
        ScoreboardFlow {
            name_buf: buf.to_string(),
            ..Default::default()
        }
    }

    /// App with just enough resources to run [`keyboard_input`] headless.
    fn input_app(score: i32, won: bool, name: &str) -> App {
        let mut game = Game::new(rustman::map::load_baked_maps().unwrap(), true).unwrap();
        game.score = score;
        game.won = won;

        let mut app = App::new();
        app.insert_resource(GameRes(game))
            .insert_resource(LevelPauseTicks::default())
            .insert_resource(ScoreboardFlow {
                name_buf: name.to_string(),
                ..Default::default()
            })
            .insert_resource(BoardLayout { tile: 20.0 })
            .insert_resource(PlayerMotion {
                from: (0, 0),
                to: (0, 0),
                progress: 1.0,
                pending_dot_hide: None,
            })
            .insert_resource(PacmanMouthCache::default())
            .insert_resource(BoardAssets::default())
            .insert_resource(ButtonInput::<KeyCode>::default())
            .insert_resource(Assets::<Mesh>::default())
            .insert_resource(Assets::<ColorMaterial>::default())
            .insert_resource(Assets::<Image>::default())
            .add_message::<KeyboardInput>()
            .add_message::<AppExit>()
            .add_systems(Update, keyboard_input);
        app
    }

    fn press(app: &mut App, key: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        app.world_mut()
            .resource_mut::<Messages<KeyboardInput>>()
            .write(KeyboardInput {
                key_code: key,
                logical_key: Key::Character("x".into()),
                state: ButtonState::Pressed,
                text: None,
                repeat: false,
                window: Entity::PLACEHOLDER,
            });
    }

    fn app_exit_requested(app: &mut App) -> bool {
        app.world_mut()
            .resource_mut::<Messages<AppExit>>()
            .drain()
            .count()
            > 0
    }

    /// Saved rows land in the executable's directory, shared by every test in this
    /// binary, so the assertions below check the in-memory result of the save:
    /// `record_score` always keeps the row this test just recorded.
    fn saved_entry(app: &App, name: &str) -> Option<ScoreEntry> {
        app.world()
            .resource::<ScoreboardFlow>()
            .entries
            .iter()
            .find(|e| e.name == name)
            .cloned()
    }

    #[test]
    fn quitting_with_q_banks_the_run_and_closes_the_app() {
        let mut app = input_app(420, false, "TESTQUIT");
        press(&mut app, KeyCode::KeyQ);
        app.update();

        assert!(app_exit_requested(&mut app), "Q must close the app");
        assert!(
            app.world().resource::<ScoreboardFlow>().saved,
            "quitting must not drop the score"
        );
        assert_eq!(
            saved_entry(&app, "TESTQUIT"),
            Some(ScoreEntry {
                name: "TESTQUIT".into(),
                score: 420
            }),
            "the quitting run must reach the scoreboard"
        );
    }

    #[test]
    fn winning_banks_the_run_before_the_next_game_starts() {
        let mut app = input_app(900, true, "TESTWIN");
        press(&mut app, KeyCode::Enter);
        app.update();

        assert!(
            !app.world().resource::<GameRes>().0.won,
            "Enter on the win screen starts a new game"
        );
        assert_eq!(
            saved_entry(&app, "TESTWIN"),
            Some(ScoreEntry {
                name: "TESTWIN".into(),
                score: 900
            }),
            "the winning run must reach the scoreboard"
        );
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
