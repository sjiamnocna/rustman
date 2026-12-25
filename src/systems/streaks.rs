//! Streak feedback: the gold trail behind a long run, and the number it drops.
//!
//! A finished run (`Game::finished_streaks`) becomes a set of tinted cells that
//! fade in from the first dot to the last, plus a number on the final cell in
//! the average colour of this level's dots with a light outline. Eating the
//! number (game side) removes it here through `sync_streak_numbers`.

use bevy::prelude::*;
use bevy::sprite::Text2d;
use bevy::text::{FontSize, FontSource};
use bevy::time::Real;
use rustman::dot_tokens::{resolve_dot_token, token_average_color};
use rustman::map::GameMap;

use crate::components::{BoardEntity, StreakNumber, StreakTrail};
use crate::constants::REF_TILE;
use crate::font::GameFont;
use crate::layout::{grid_to_world, layout_scale};
use crate::resources::{BoardAssets, BoardLayout, GameRes};

/// Trail tint: a warm gold, distinct from the pellet colour but related to it.
const TRAIL: Color = Color::srgb(1.0, 0.78, 0.12);
const TRAIL_MAX_ALPHA: f32 = 0.45;
const TRAIL_FADE_SECS: f32 = 0.25;
const TRAIL_STAGGER_SECS: f32 = 0.03;
const TRAIL_HOLD_SECS: f32 = 5.0;
const TRAIL_OUT_SECS: f32 = 1.5;

/// Outline of the number: dark, so it reads against the gold trail underneath.
const OUTLINE: Color = Color::srgb(0.06, 0.05, 0.10);
/// Pellet colour used when a level has no baked dot token.
const PELLET: Color = Color::srgb(0.95, 0.95, 0.6);
/// Halo drawn behind the glyph: a scaled-up copy reads as an outline.
const OUTLINE_SCALE: f32 = 1.28;

/// Turn freshly finished runs into trail cells and pick-up numbers.
pub fn spawn_streak_effects(
    mut commands: Commands,
    mut game: ResMut<GameRes>,
    layout: Res<BoardLayout>,
    time: Res<Time<Real>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut board_assets: ResMut<BoardAssets>,
    font: Option<Res<GameFont>>,
) {
    if game.0.finished_streaks.is_empty() {
        return;
    }
    let streaks = std::mem::take(&mut game.0.finished_streaks);
    let tile = layout.tile;
    let scale = layout_scale(tile);
    let (w, h) = (game.0.current_map.width, game.0.current_map.height);
    let spawned_at = time.elapsed_secs();

    let trail_mesh = meshes.add(Rectangle::new(REF_TILE * 0.9, REF_TILE * 0.9));
    board_assets.meshes.push(trail_mesh.clone());

    for streak in streaks {
        for (i, (x, y)) in streak.cells.iter().enumerate() {
            let pos = grid_to_world(*x, *y, w, h, tile);
            let material = materials.add(ColorMaterial::from_color(TRAIL.with_alpha(0.0)));
            board_assets.materials.push(material.clone());
            commands.spawn((
                BoardEntity,
                StreakTrail {
                    spawned_at,
                    delay: i as f32 * TRAIL_STAGGER_SECS,
                },
                Mesh2d(trail_mesh.clone()),
                MeshMaterial2d(material),
                Transform::from_xyz(pos.x, pos.y, 0.4).with_scale(scale),
            ));
        }

        let Some(font) = font.as_ref() else {
            continue;
        };
        let (x, y) = *streak.cells.last().expect("a finished streak has cells");
        let pos = grid_to_world(x, y, w, h, tile);
        let label = streak.points.to_string();
        let fill = dot_tint(&game.0.current_map);
        commands
            .spawn((
                BoardEntity,
                StreakNumber { x, y },
                Transform::from_xyz(pos.x, pos.y, 1.2).with_scale(scale),
            ))
            .with_children(|parent| {
                parent.spawn((
                    Text2d::new(label.clone()),
                    number_font(font),
                    TextColor(OUTLINE),
                    Transform::from_xyz(0.0, 0.0, 0.0).with_scale(Vec3::splat(OUTLINE_SCALE)),
                ));
                parent.spawn((
                    Text2d::new(label),
                    number_font(font),
                    TextColor(fill),
                    Transform::from_xyz(0.0, 0.0, 0.1),
                ));
            });
    }
}

/// Fade each trail cell in along the run, then out again after the hold.
pub fn animate_streak_trails(
    mut commands: Commands,
    // Real time: the virtual clock is paused in snapshot mode and would freeze
    // the fade before anything becomes visible.
    time: Res<Time<Real>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    trails: Query<(Entity, &StreakTrail, &MeshMaterial2d<ColorMaterial>)>,
) {
    let now = time.elapsed_secs();
    for (entity, trail, material) in &trails {
        let age = now - trail.spawned_at - trail.delay;
        if age < 0.0 {
            continue;
        }
        let fade_in = (age / TRAIL_FADE_SECS).clamp(0.0, 1.0);
        let fade_out = ((age - TRAIL_HOLD_SECS) / TRAIL_OUT_SECS).clamp(0.0, 1.0);
        if fade_out >= 1.0 {
            commands.entity(entity).despawn();
            materials.remove(&material.0);
            continue;
        }
        if let Some(mut material) = materials.get_mut(&material.0) {
            material.color = TRAIL.with_alpha(TRAIL_MAX_ALPHA * fade_in * (1.0 - fade_out));
        }
    }
}

/// Follow the lying numbers: the label tracks the points they are still worth,
/// and a number the player ate — or one that counted down to nothing — goes away.
pub fn sync_streak_numbers(
    mut commands: Commands,
    game: Res<GameRes>,
    numbers: Query<(Entity, &StreakNumber)>,
    children: Query<&Children>,
    mut labels: Query<&mut Text2d>,
) {
    for (entity, number) in &numbers {
        let Some(reward) = game
            .0
            .rewards
            .iter()
            .find(|r| r.x == number.x && r.y == number.y)
        else {
            commands.entity(entity).despawn();
            continue;
        };
        let label = reward.points.to_string();
        let Ok(kids) = children.get(entity) else {
            continue;
        };
        for child in kids.iter() {
            if let Ok(mut text) = labels.get_mut(child)
                && text.0 != label
            {
                text.0 = label.clone();
            }
        }
    }
}

fn number_font(font: &GameFont) -> TextFont {
    TextFont {
        font: FontSource::Handle(font.0.clone()),
        font_size: FontSize::Px(REF_TILE * 0.62),
        ..default()
    }
}

/// The average colour of this level's dots (token art or the plain pellet).
fn dot_tint(map: &GameMap) -> Color {
    resolve_dot_token(&map.dot_token)
        .map(token_average_color)
        .unwrap_or(PELLET)
}
