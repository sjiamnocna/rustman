//! Screen-space overlays: the F2 restart prompt (brick-pattern panel with
//! Continue / Restart buttons) and the game-over scoreboard (name entry +
//! top scores from `scores.csv`).

use bevy::prelude::*;
use bevy::ui::widget::{ImageNode, Text as UiText};
use rustman::gameplay::Game;
use rustman::scoreboard::{last_name_path, load_last_name, load_scores, scores_path};
use rustman::wall_materials::wall_material_handle;

use crate::components::{PromptUi, ScoreboardUi};
use crate::resources::{
    GameRes, PromptPanelAssets, RestartConfirmPending, ScoreboardFlow, ScoreboardPhase,
    ScoreboardTextCache,
};

const YELLOW: Color = Color::srgb(1.0, 0.85, 0.2);
const WHITE: Color = Color::srgb(0.95, 0.95, 0.98);
const PANEL_BG: Color = Color::srgba(0.02, 0.03, 0.10, 0.88);
const BUTTON_BG: Color = Color::srgba(0.10, 0.12, 0.30, 0.95);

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

fn text_bundle(content: &str, size: f32, color: Color) -> impl Bundle {
    (
        UiText::new(content),
        TextFont {
            font_size: size,
            ..default()
        },
        TextColor(color),
    )
}

fn spawn_prompt_panel(
    commands: &mut Commands,
    assets: &mut PromptPanelAssets,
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
        .spawn((PromptUi, centered_root()))
        .with_children(|p| {
            // Brick-pattern frame around a dark inner panel.
            p.spawn((
                PromptUi,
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
                        PromptUi,
                        Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(12.0),
                            padding: UiRect::axes(Val::Px(30.0), Val::Px(18.0)),
                            ..default()
                        },
                        BackgroundColor(PANEL_BG),
                    ))
                    .with_children(|col| {
                        col.spawn((PromptUi, text_bundle("RESTART?", 26.0, YELLOW)));
                        col.spawn((
                            PromptUi,
                            text_bundle(
                                "Do you really want to restart the game?\n\
                                 Press F2 again to restart — ESC to continue playing.",
                                16.0,
                                WHITE,
                            ),
                        ));
                        col.spawn((
                            PromptUi,
                            Node {
                                flex_direction: FlexDirection::Row,
                                row_gap: Val::Px(14.0),
                                ..default()
                            },
                        ))
                        .with_children(|row| {
                            for label in ["CONTINUE (ESC)", "RESTART (F2)"] {
                                row.spawn((
                                    PromptUi,
                                    Node {
                                        padding: UiRect::axes(Val::Px(14.0), Val::Px(8.0)),
                                        border: UiRect::all(Val::Px(2.0)),
                                        ..default()
                                    },
                                    BorderColor::all(WHITE),
                                    BackgroundColor(BUTTON_BG),
                                    UiText::new(label),
                                    TextFont {
                                        font_size: 15.0,
                                        ..default()
                                    },
                                    TextColor(WHITE),
                                ));
                            }
                        });
                    });
            });
        });
}

pub fn sync_restart_prompt_ui(
    mut commands: Commands,
    prompt: Res<RestartConfirmPending>,
    q: Query<Entity, With<PromptUi>>,
    mut assets: ResMut<PromptPanelAssets>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let shown = !q.is_empty();
    if prompt.0 && !shown {
        spawn_prompt_panel(&mut commands, &mut assets, &mut images, &mut materials);
    } else if !prompt.0 && shown {
        for e in &q {
            commands.entity(e).despawn();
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
            if flow.entries.is_empty() {
                s.push_str("(no scores yet)\n");
            } else {
                for (i, e) in flow.entries.iter().enumerate() {
                    s.push_str(&format!("{:>2}. {:<12} {:>6}\n", i + 1, e.name, e.score));
                }
            }
            s.push_str("\nF2 / Enter — new game");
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
) {
    let active = game.0.game_over && !game.0.won;
    if active && flow.phase == ScoreboardPhase::Hidden {
        flow.phase = ScoreboardPhase::EnterName;
        flow.name_buf = load_last_name(&last_name_path());
        flow.entries = load_scores(&scores_path());
    }
    if !active && flow.phase != ScoreboardPhase::Hidden {
        flow.phase = ScoreboardPhase::Hidden;
        flow.name_buf.clear();
    }

    let shown = !q_ui.is_empty();
    if flow.phase != ScoreboardPhase::Hidden && !shown {
        commands
            .spawn((ScoreboardUi, centered_root()))
            .with_children(|p| {
                p.spawn((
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
    } else if flow.phase == ScoreboardPhase::Hidden && shown {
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
