//! Scoreboard overlay: a brick-framed table (title, name line, ranked rows,
//! hint) shown in the middle of the screen on game over and on manual F2
//! ("REALLY START A NEW GAME?"), Pacman-from-Zoner style.

use bevy::prelude::*;
use bevy::ui::widget::{ImageNode, Text as UiText};
use rustman::gameplay::Game;
use rustman::scoreboard::{
    last_name_path, load_last_name, load_scores, sanitize_name, scores_path,
};
use rustman::wall_materials::wall_material_handle;

use crate::components::ScoreboardUi;
use crate::font::GameFont;
use crate::resources::{
    BrickPanelAssets, GameRes, ScoreboardFlow, ScoreboardPhase, ScoreboardTextCache,
};

const YELLOW: Color = Color::srgb(1.0, 0.85, 0.2);
const WHITE: Color = Color::srgb(0.95, 0.95, 0.98);
const GRAY: Color = Color::srgb(0.62, 0.66, 0.75);
const PANEL_BG: Color = Color::srgba(0.02, 0.03, 0.10, 0.88);

/// Placeholder shown in the name field while the buffer is empty.
const NAME_PLACEHOLDER: &str = "PLAYER NAME";

/// Cursor blinks about twice per second; without a clock (headless tests) it stays on.
fn cursor_visible(time: Option<&Time>) -> bool {
    time.is_none_or(|t| ((t.elapsed_secs_f64() * 2.0) as u64).is_multiple_of(2))
}

fn centered_root() -> Node {
    Node {
        position_type: PositionType::Absolute,
        top: Val::Px(0.0),
        left: Val::Px(0.0),
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    }
}

fn text_node(
    commands: &mut ChildSpawnerCommands,
    font: &Handle<Font>,
    content: String,
    size: f32,
    color: Color,
) {
    commands.spawn((
        ScoreboardUi,
        UiText::new(content),
        TextFont {
            font: FontSource::Handle(font.clone()),
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
    ));
}

/// Name-entry line: prompt + value with a blinking cursor. While the buffer
/// is empty the value shows the gray `PLAYER NAME` placeholder, which disappears
/// as soon as the player starts typing.
fn name_entry_row(
    commands: &mut ChildSpawnerCommands,
    font: &Handle<Font>,
    prompt: String,
    suffix: Option<String>,
    buf: &str,
    cursor_on: bool,
) {
    commands
        .spawn((
            ScoreboardUi,
            Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(4.0),
                ..default()
            },
        ))
        .with_children(|row| {
            text_node(row, font, prompt, 17.0, WHITE);
            let cursor = if cursor_on { "_" } else { " " };
            let (value, color) = if buf.is_empty() {
                (format!("{NAME_PLACEHOLDER}{cursor}"), GRAY)
            } else {
                (format!("{buf}{cursor}"), WHITE)
            };
            text_node(row, font, value, 17.0, color);
            if let Some(suffix) = suffix {
                text_node(row, font, suffix, 17.0, GRAY);
            }
        });
}

fn spawn_scoreboard_panel(
    commands: &mut Commands,
    font: &GameFont,
    cursor_on: bool,
    assets: &mut BrickPanelAssets,
    images: &mut Assets<Image>,
    materials: &mut Assets<ColorMaterial>,
    game: &Game,
    flow: &ScoreboardFlow,
) {
    if assets.image.is_none() {
        let (mat, img) = wall_material_handle("bricks", images, materials);
        assets.material = Some(mat);
        assets.image = Some(img);
    }
    let brick = assets.image.clone().expect("brick image just created");

    let (title, hint) = match flow.phase {
        ScoreboardPhase::EnterName => (
            "GAME OVER".to_string(),
            "Enter — save score    F2 — new game".to_string(),
        ),
        ScoreboardPhase::Scores => (
            "TOP SCORES".to_string(),
            "F2 / Enter — new game".to_string(),
        ),
        ScoreboardPhase::ConfirmRestart => (
            "REALLY START A NEW GAME?".to_string(),
            "F2 — new game    ESC — continue playing".to_string(),
        ),
        ScoreboardPhase::Hidden => return,
    };

    let current_name = sanitize_name(&flow.name_buf);

    commands
        .spawn((ScoreboardUi, centered_root()))
        .with_children(|p| {
            // Brick-pattern frame around a dark inner panel.
            p.spawn((
                ScoreboardUi,
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: UiRect::all(Val::Px(6.0)),
                    ..default()
                },
                ImageNode {
                    image: brick,
                    ..default()
                },
            ))
            .with_children(|frame| {
                frame
                    .spawn((
                        ScoreboardUi,
                        Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(8.0),
                            padding: UiRect::axes(Val::Px(36.0), Val::Px(20.0)),
                            border: UiRect::all(Val::Px(3.0)),
                            min_width: Val::Px(320.0),
                            ..default()
                        },
                        BackgroundColor(PANEL_BG),
                        BorderColor::all(YELLOW),
                    ))
                    .with_children(|panel| {
                        let font = &font.0;
                        text_node(panel, font, title, 26.0, YELLOW);
                        match flow.phase {
                            ScoreboardPhase::EnterName => name_entry_row(
                                panel,
                                font,
                                format!("Score: {}   Enter your name:  > ", game.score),
                                None,
                                &flow.name_buf,
                                cursor_on,
                            ),
                            ScoreboardPhase::ConfirmRestart => name_entry_row(
                                panel,
                                font,
                                format!("Score: {}   Name: > ", game.score),
                                Some(format!(
                                    "  (Enter — save score{})",
                                    if flow.saved { ", saved" } else { "" }
                                )),
                                &flow.name_buf,
                                cursor_on,
                            ),
                            ScoreboardPhase::Scores => text_node(
                                panel,
                                font,
                                format!("Your score: {}", game.score),
                                17.0,
                                WHITE,
                            ),
                            ScoreboardPhase::Hidden => {}
                        }
                        // Scoreboard table: header + one row per entry.
                        text_node(
                            panel,
                            font,
                            " #   NAME         SCORE".to_string(),
                            15.0,
                            GRAY,
                        );
                        if flow.entries.is_empty() {
                            text_node(panel, font, "(no scores yet)".to_string(), 16.0, GRAY);
                        } else {
                            for (i, e) in flow.entries.iter().enumerate() {
                                let highlight = !current_name.is_empty() && e.name == current_name;
                                let row = format!("{:>2}. {:<12} {:>6}", i + 1, e.name, e.score);
                                text_node(
                                    panel,
                                    font,
                                    row,
                                    16.0,
                                    if highlight { YELLOW } else { WHITE },
                                );
                            }
                        }
                        text_node(panel, font, hint, 14.0, GRAY);
                    });
            });
        });
}

/// Everything that affects the rendered panel, hashed into one cache key.
/// `cursor_on` is included so the blinking cursor triggers a rebuild on toggle.
fn panel_signature(game: &Game, flow: &ScoreboardFlow, cursor_on: bool) -> String {
    let entries = flow
        .entries
        .iter()
        .map(|e| format!("{}={}", e.name, e.score))
        .collect::<Vec<_>>()
        .join(";");
    format!(
        "{:?}|{}|{}|{}|{}|{}",
        flow.phase, flow.name_buf, flow.saved, game.score, entries, cursor_on
    )
}

pub fn sync_scoreboard_ui(
    mut commands: Commands,
    font: Res<GameFont>,
    time: Option<Res<Time>>,
    game: Res<GameRes>,
    mut flow: ResMut<ScoreboardFlow>,
    mut cache: ResMut<ScoreboardTextCache>,
    q_ui: Query<Entity, With<ScoreboardUi>>,
    mut assets: ResMut<BrickPanelAssets>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    // Game over (not won) opens the scoreboard automatically.
    if game.0.game_over && !game.0.won && flow.phase == ScoreboardPhase::Hidden {
        flow.phase = ScoreboardPhase::EnterName;
        flow.name_buf = load_last_name(&last_name_path());
        flow.entries = load_scores(&scores_path());
        flow.saved = false;
    }

    let visible = flow.phase != ScoreboardPhase::Hidden;
    let cursor_on = cursor_visible(time.as_deref());
    let signature = if visible {
        panel_signature(&game.0, &flow, cursor_on)
    } else {
        String::new()
    };

    // Rebuild the whole panel only when something changed.
    if cache.0 == signature && visible == !q_ui.is_empty() {
        return;
    }
    for e in &q_ui {
        commands.entity(e).despawn();
    }
    cache.0 = signature;
    if visible {
        spawn_scoreboard_panel(
            &mut commands,
            &font,
            cursor_on,
            &mut assets,
            &mut images,
            &mut materials,
            &game.0,
            &flow,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resources::{BrickPanelAssets, ScoreboardTextCache};
    use rustman::map::load_baked_maps;

    fn test_app() -> App {
        let mut app = App::new();
        let game = Game::new(load_baked_maps().unwrap(), false).unwrap();
        app.insert_resource(GameRes(game));
        app.insert_resource(ScoreboardFlow::default());
        app.insert_resource(ScoreboardTextCache::default());
        app.insert_resource(BrickPanelAssets::default());
        app.insert_resource(Assets::<Image>::default());
        app.insert_resource(Assets::<ColorMaterial>::default());
        let mut fonts = Assets::<Font>::default();
        let font = fonts.add(Font::from_bytes(crate::font::GAME_FONT_BYTES.to_vec()));
        app.insert_resource(fonts);
        app.insert_resource(GameFont(font));
        app.add_systems(Update, sync_scoreboard_ui);
        app
    }

    fn overlay_count(app: &mut App) -> usize {
        let world = app.world_mut();
        let mut q = world.query::<&ScoreboardUi>();
        q.iter(world).count()
    }

    fn ui_texts(app: &mut App) -> Vec<String> {
        let world = app.world_mut();
        let mut q = world.query::<&UiText>();
        q.iter(world).map(|t| t.0.clone()).collect()
    }

    #[test]
    fn overlay_spawns_on_confirm_restart_and_despawns_on_hidden() {
        let mut app = test_app();
        app.update();
        assert_eq!(overlay_count(&mut app), 0);

        app.world_mut().resource_mut::<ScoreboardFlow>().phase = ScoreboardPhase::ConfirmRestart;
        app.update();
        assert!(
            overlay_count(&mut app) > 0,
            "overlay entities should exist in ConfirmRestart"
        );

        app.world_mut().resource_mut::<ScoreboardFlow>().phase = ScoreboardPhase::Hidden;
        app.update();
        assert_eq!(overlay_count(&mut app), 0, "overlay should be despawned");
    }

    #[test]
    fn game_over_auto_opens_enter_name() {
        let mut app = test_app();
        app.world_mut().resource_mut::<GameRes>().0.game_over = true;
        app.update();
        assert_eq!(
            app.world().resource::<ScoreboardFlow>().phase,
            ScoreboardPhase::EnterName
        );
        assert!(overlay_count(&mut app) > 0);
    }

    #[test]
    fn name_entry_shows_placeholder_until_typing_starts() {
        let mut app = test_app();
        {
            let mut flow = app.world_mut().resource_mut::<ScoreboardFlow>();
            flow.phase = ScoreboardPhase::EnterName;
            flow.name_buf.clear();
        }
        app.update();
        let texts = ui_texts(&mut app);
        assert!(
            texts.iter().any(|t| t.contains("PLAYER NAME")),
            "placeholder should be visible while the buffer is empty: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t.ends_with('_')),
            "cursor should be visible: {texts:?}"
        );

        app.world_mut()
            .resource_mut::<ScoreboardFlow>()
            .name_buf
            .push_str("JANČA");
        app.update();
        let texts = ui_texts(&mut app);
        assert!(
            texts.iter().any(|t| t.starts_with("JANČA")),
            "typed name should replace the placeholder: {texts:?}"
        );
        assert!(
            !texts.iter().any(|t| t.contains("PLAYER NAME")),
            "placeholder must disappear once typing starts: {texts:?}"
        );
    }

    #[test]
    fn name_entry_cursor_blinks_with_time() {
        let mut app = test_app();
        app.insert_resource(Time::<()>::default());
        {
            let mut flow = app.world_mut().resource_mut::<ScoreboardFlow>();
            flow.phase = ScoreboardPhase::EnterName;
            flow.name_buf = "X".to_string();
        }
        app.update();
        let texts = ui_texts(&mut app);
        assert!(
            texts.iter().any(|t| t == "X_"),
            "cursor on at t=0: {texts:?}"
        );

        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_millis(600));
        app.update();
        let texts = ui_texts(&mut app);
        assert!(
            texts.iter().any(|t| t == "X "),
            "cursor off at t=0.6s: {texts:?}"
        );

        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_millis(500));
        app.update();
        let texts = ui_texts(&mut app);
        assert!(
            texts.iter().any(|t| t == "X_"),
            "cursor back on at t=1.1s: {texts:?}"
        );
    }
}
