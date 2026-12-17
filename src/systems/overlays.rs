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
use crate::resources::{
    BrickPanelAssets, GameRes, ScoreboardFlow, ScoreboardPhase, ScoreboardTextCache,
};

const YELLOW: Color = Color::srgb(1.0, 0.85, 0.2);
const WHITE: Color = Color::srgb(0.95, 0.95, 0.98);
const GRAY: Color = Color::srgb(0.62, 0.66, 0.75);
const PANEL_BG: Color = Color::srgba(0.02, 0.03, 0.10, 0.88);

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

fn text_node(commands: &mut ChildSpawnerCommands, content: String, size: f32, color: Color) {
    commands.spawn((
        ScoreboardUi,
        UiText::new(content),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
    ));
}

fn spawn_scoreboard_panel(
    commands: &mut Commands,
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

    let (title, name_line, hint) = match flow.phase {
        ScoreboardPhase::EnterName => (
            "GAME OVER".to_string(),
            format!(
                "Score: {}   Enter your name:  > {}_",
                game.score, flow.name_buf
            ),
            "Enter — save score    F2 — new game".to_string(),
        ),
        ScoreboardPhase::Scores => (
            "TOP SCORES".to_string(),
            format!("Your score: {}", game.score),
            "F2 / Enter — new game".to_string(),
        ),
        ScoreboardPhase::ConfirmRestart => (
            "REALLY START A NEW GAME?".to_string(),
            format!(
                "Score: {}   Name: > {}_  (Enter — save score{})",
                game.score,
                flow.name_buf,
                if flow.saved { ", saved" } else { "" }
            ),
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
                        text_node(panel, title, 26.0, YELLOW);
                        text_node(panel, name_line, 17.0, WHITE);
                        // Scoreboard table: header + one row per entry.
                        text_node(panel, " #   NAME         SCORE".to_string(), 15.0, GRAY);
                        if flow.entries.is_empty() {
                            text_node(panel, "(no scores yet)".to_string(), 16.0, GRAY);
                        } else {
                            for (i, e) in flow.entries.iter().enumerate() {
                                let highlight = !current_name.is_empty() && e.name == current_name;
                                let row = format!("{:>2}. {:<12} {:>6}", i + 1, e.name, e.score);
                                text_node(panel, row, 16.0, if highlight { YELLOW } else { WHITE });
                            }
                        }
                        text_node(panel, hint, 14.0, GRAY);
                    });
            });
        });
}

/// Everything that affects the rendered panel, hashed into one cache key.
fn panel_signature(game: &Game, flow: &ScoreboardFlow) -> String {
    let entries = flow
        .entries
        .iter()
        .map(|e| format!("{}={}", e.name, e.score))
        .collect::<Vec<_>>()
        .join(";");
    format!(
        "{:?}|{}|{}|{}|{}",
        flow.phase, flow.name_buf, flow.saved, game.score, entries
    )
}

pub fn sync_scoreboard_ui(
    mut commands: Commands,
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
    let signature = if visible {
        panel_signature(&game.0, &flow)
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
        app.add_systems(Update, sync_scoreboard_ui);
        app
    }

    fn overlay_count(app: &mut App) -> usize {
        let world = app.world_mut();
        let mut q = world.query::<&ScoreboardUi>();
        q.iter(world).count()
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
}
