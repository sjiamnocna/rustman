//! Scoreboard overlay: brick-framed panel shown on game over (name entry +
//! top scores from `scores.csv`) and on manual F2 ("Really start a new game?").

use bevy::prelude::*;
use bevy::ui::widget::{ImageNode, Text as UiText};
use rustman::gameplay::Game;
use rustman::scoreboard::{last_name_path, load_last_name, load_scores, scores_path};
use rustman::wall_materials::wall_material_handle;

use crate::components::ScoreboardUi;
use crate::resources::{
    BrickPanelAssets, GameRes, ScoreboardFlow, ScoreboardPhase, ScoreboardTextCache,
};

const YELLOW: Color = Color::srgb(1.0, 0.85, 0.2);
const WHITE: Color = Color::srgb(0.95, 0.95, 0.98);
const PANEL_BG: Color = Color::srgba(0.02, 0.03, 0.10, 0.88);

fn centered_root() -> Node {
    Node {
        position_type: PositionType::Absolute,
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    }
}

fn spawn_scoreboard_panel(
    commands: &mut Commands,
    assets: &mut BrickPanelAssets,
    images: &mut Assets<Image>,
    materials: &mut Assets<ColorMaterial>,
) {
    if assets.image.is_none() {
        let (mat, img) = wall_material_handle("bricks", images, materials);
        assets.material = Some(mat);
        assets.image = Some(img);
    }
    let brick = assets.image.clone().expect("brick image just created");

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
                frame.spawn((
                    ScoreboardUi,
                    Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        padding: UiRect::axes(Val::Px(34.0), Val::Px(22.0)),
                        border: UiRect::all(Val::Px(3.0)),
                        ..default()
                    },
                    BackgroundColor(PANEL_BG),
                    BorderColor::all(YELLOW),
                    UiText::new(""),
                    TextFont {
                        font_size: 18.0,
                        ..default()
                    },
                    TextColor(WHITE),
                ));
            });
        });
}

fn push_entries(s: &mut String, flow: &ScoreboardFlow) {
    if flow.entries.is_empty() {
        s.push_str("(no scores yet)\n");
    } else {
        for (i, e) in flow.entries.iter().enumerate() {
            s.push_str(&format!("{:>2}. {:<12} {:>6}\n", i + 1, e.name, e.score));
        }
    }
}

fn scoreboard_text(game: &Game, flow: &ScoreboardFlow) -> String {
    match flow.phase {
        ScoreboardPhase::EnterName => format!(
            "GAME OVER\n\nScore: {}\n\nEnter your name:\n> {}_\n\n\
             Enter — save score    F2 — new game",
            game.score, flow.name_buf
        ),
        ScoreboardPhase::Scores => {
            let mut s = format!("GAME OVER — TOP SCORES\n\nYour score: {}\n\n", game.score);
            push_entries(&mut s, flow);
            s.push_str("\nF2 / Enter — new game");
            s
        }
        ScoreboardPhase::ConfirmRestart => {
            let mut s = format!(
                "REALLY START A NEW GAME?\n\nScore: {}\nName: > {}_  (Enter — save score{})\n\n",
                game.score,
                flow.name_buf,
                if flow.saved { ", saved" } else { "" }
            );
            push_entries(&mut s, flow);
            s.push_str("\nF2 — new game    ESC — continue playing");
            s
        }
        ScoreboardPhase::Hidden => String::new(),
    }
}

pub fn sync_scoreboard_ui(
    mut commands: Commands,
    game: Res<GameRes>,
    mut flow: ResMut<ScoreboardFlow>,
    mut cache: ResMut<ScoreboardTextCache>,
    q_ui: Query<Entity, With<ScoreboardUi>>,
    mut q_text: Query<&mut UiText, With<ScoreboardUi>>,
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
    let shown = !q_ui.is_empty();
    if visible && !shown {
        spawn_scoreboard_panel(&mut commands, &mut assets, &mut images, &mut materials);
    } else if !visible && shown {
        for e in &q_ui {
            commands.entity(e).despawn();
        }
        return;
    }

    let text = scoreboard_text(&game.0, &flow);
    if cache.0 != text {
        cache.0.clone_from(&text);
        for mut t in &mut q_text {
            *t = UiText::new(text.clone());
        }
    }
}
