//! Streak feedback: the gold trail behind a long run, and the number it drops.
//!
//! A finished run (`Game::finished_streaks`) becomes a set of tinted cells that
//! fade in from the first dot to the last, plus a number on the final cell in
//! the average colour of this level's dots with a light outline. The number is
//! worth one point per cell and loses a point every few ticks, so the tint
//! shortens behind it — first dot first — and leaves when the number is eaten or
//! counts down to nothing.

use bevy::prelude::*;
use bevy::sprite::Text2d;
use bevy::text::{FontSize, FontSource};
use bevy::time::Real;
use rustman::dot_tokens::{resolve_dot_token, token_average_color};
use rustman::gameplay::REWARD_DECAY_TICKS;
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
/// How long what is left of the tint takes to go once the number is gone.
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
        let cells = streak.cells.len();
        for (i, (x, y)) in streak.cells.iter().enumerate() {
            let pos = grid_to_world(*x, *y, w, h, tile);
            let material = materials.add(ColorMaterial::from_color(TRAIL.with_alpha(0.0)));
            board_assets.materials.push(material.clone());
            commands.spawn((
                BoardEntity,
                StreakTrail {
                    spawned_at,
                    delay: i as f32 * TRAIL_STAGGER_SECS,
                    streak: streak.id,
                    from_end: cells - 1 - i,
                    cells,
                    share: 1.0,
                    fade_out_at: None,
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

/// Fade each trail cell in along the run, then let the trail shorten cell by
/// cell as its number counts down, and leave when the number does.
///
/// The number is worth one point per cell, so every lost point takes one cell off
/// the tail: the cell visited first goes first, and each cell spends the whole
/// interval of its point fading out evenly. Eaten — or counted down to nothing —
/// the number takes the rest of the tint with it.
pub fn animate_streak_trails(
    mut commands: Commands,
    // Real time: the virtual clock is paused in snapshot mode and would freeze
    // the fade before anything becomes visible.
    time: Res<Time<Real>>,
    game: Res<GameRes>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut trails: Query<(Entity, &mut StreakTrail, &MeshMaterial2d<ColorMaterial>)>,
) {
    let now = time.elapsed_secs();
    for (entity, mut trail, material) in &mut trails {
        let age = now - trail.spawned_at - trail.delay;
        match game.0.rewards.iter().find(|r| r.id == trail.streak) {
            // The countdown drives the tint: real time would keep shortening it
            // during a bust pause or under the scoreboard.
            Some(number) => trail.share = cell_share(trail.from_end, trail.cells, number.age),
            // Eaten, or counted down to nothing: freeze the share where it
            // stands and let what is left go out.
            None if trail.fade_out_at.is_none() => trail.fade_out_at = Some(age.max(0.0)),
            None => {}
        }
        if age < 0.0 {
            continue;
        }
        let fade_in = (age / TRAIL_FADE_SECS).clamp(0.0, 1.0);
        let fade_out = match trail.fade_out_at {
            Some(start) => ((age - start) / TRAIL_OUT_SECS).clamp(0.0, 1.0),
            None => 0.0,
        };
        if fade_out >= 1.0 {
            commands.entity(entity).despawn();
            materials.remove(&material.0);
            continue;
        }
        if let Some(mut material) = materials.get_mut(&material.0) {
            let alpha = TRAIL_MAX_ALPHA * fade_in * trail.share * (1.0 - fade_out);
            material.color = TRAIL.with_alpha(alpha);
        }
    }
}

/// How much of a cell's tint is still owed: the cells nearest the number go last,
/// so a cell `from_end` places back is gone once the number is worth that many
/// points, and fades evenly across the point it loses on the way out.
fn cell_share(from_end: usize, cells: usize, age_ticks: u32) -> f32 {
    let worth = cells as f32 - age_ticks as f32 / REWARD_DECAY_TICKS as f32;
    (worth - from_end as f32).clamp(0.0, 1.0)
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

#[cfg(test)]
mod tests {
    use super::*;
    use rustman::gameplay::{Game, StreakReward};
    use rustman::map::load_baked_maps;
    use std::time::Duration;

    const STREAK: u32 = 4;
    /// A run long enough to disagree with itself: seven cells, seven points.
    const CELLS: usize = 7;

    struct TrailApp {
        app: App,
        /// One cell per index back from the number, each with its own material.
        cells: Vec<(Entity, Handle<ColorMaterial>)>,
    }

    /// A headless app with a full [`CELLS`]-cell trail of streak [`STREAK`], plus
    /// the number it belongs to when `number_lies` is set.
    fn trail_app(number_lies: bool) -> TrailApp {
        let mut app = App::new();
        let mut game = Game::new(load_baked_maps().unwrap(), false).unwrap();
        if number_lies {
            game.rewards.push(StreakReward {
                x: 1,
                y: 1,
                points: CELLS as i32,
                age: 0,
                id: STREAK,
            });
        }
        app.insert_resource(GameRes(game));
        app.insert_resource(Time::<Real>::default());
        let mut materials = Assets::<ColorMaterial>::default();
        app.add_systems(Update, animate_streak_trails);
        let mut cells = Vec::new();
        for from_end in 0..CELLS {
            let material = materials.add(ColorMaterial::from_color(TRAIL.with_alpha(0.0)));
            let cell = app
                .world_mut()
                .spawn((
                    StreakTrail {
                        spawned_at: 0.0,
                        delay: 0.0,
                        streak: STREAK,
                        from_end,
                        cells: CELLS,
                        share: 1.0,
                        fade_out_at: None,
                    },
                    MeshMaterial2d(material.clone()),
                ))
                .id();
            cells.push((cell, material));
        }
        app.insert_resource(materials);
        TrailApp { app, cells }
    }

    /// Run one frame with the number aged to `ticks` simulation ticks.
    fn tick(t: &mut TrailApp, ticks: u32, secs: f32) {
        if let Some(number) = t
            .app
            .world_mut()
            .resource_mut::<GameRes>()
            .0
            .rewards
            .first_mut()
        {
            number.age = ticks;
        }
        t.app
            .world_mut()
            .resource_mut::<Time<Real>>()
            .advance_by(Duration::from_secs_f32(secs));
        t.app.update();
    }

    fn alive_cells(t: &TrailApp) -> usize {
        t.cells
            .iter()
            .filter(|(entity, _)| t.app.world().get::<StreakTrail>(*entity).is_some())
            .count()
    }

    /// Tint alpha of the cell `from_end` places back from the number.
    fn alpha(t: &TrailApp, from_end: usize) -> f32 {
        let materials = t.app.world().resource::<Assets<ColorMaterial>>();
        materials
            .get(&t.cells[from_end].1)
            .expect("the live cell keeps its material")
            .color
            .to_srgba()
            .alpha
    }

    fn full(t: &TrailApp, from_end: usize) -> bool {
        (alpha(t, from_end) - TRAIL_MAX_ALPHA).abs() < 0.01
    }

    #[test]
    fn trail_is_whole_while_the_number_still_has_all_its_points() {
        let mut t = trail_app(true);
        tick(&mut t, 0, 2.0);
        assert_eq!(alive_cells(&t), CELLS);
        for from_end in 0..CELLS {
            assert!(full(&t, from_end), "cell {from_end} should be at full tint");
        }
    }

    #[test]
    fn trail_shortens_from_the_first_visited_cell() {
        let mut t = trail_app(true);
        // Two points gone: the two cells furthest from the number are dark.
        let decay = REWARD_DECAY_TICKS;
        tick(&mut t, 2 * decay, 2.0);
        assert!(!full(&t, CELLS - 1), "the first dot of the run goes first");
        assert!(!full(&t, CELLS - 2), "then the one after it");
        assert!(
            full(&t, CELLS - 3),
            "the tint stops at the number's remaining worth"
        );
        assert!(full(&t, 0), "the cell under the number keeps its tint");
    }

    #[test]
    fn every_cell_fades_evenly_across_the_point_it_loses() {
        let mut t = trail_app(true);
        let decay = REWARD_DECAY_TICKS;
        // Land halfway through the point the second-from-last cell is losing.
        tick(&mut t, decay + decay / 2, 2.0);
        let mid = alpha(&t, CELLS - 2);
        assert!(
            (mid - TRAIL_MAX_ALPHA / 2.0).abs() < 0.02,
            "half a point lost should mean half the tint, got {mid}"
        );
    }

    #[test]
    fn eating_the_number_takes_the_whole_trail_with_it() {
        let mut t = trail_app(true);
        tick(&mut t, 0, 2.0);
        assert_eq!(alive_cells(&t), CELLS);
        t.app
            .world_mut()
            .resource_mut::<GameRes>()
            .0
            .rewards
            .clear();
        tick(&mut t, 0, 0.1); // notices the missing number
        tick(&mut t, 0, TRAIL_OUT_SECS + 0.2);
        assert_eq!(alive_cells(&t), 0, "no number, no tint to point at it");
    }

    #[test]
    fn a_number_that_ran_out_leaves_no_tint_behind() {
        let mut t = trail_app(false);
        tick(&mut t, 0, 0.1); // sees that the number is already gone
        tick(&mut t, 0, TRAIL_OUT_SECS + 0.2);
        assert_eq!(alive_cells(&t), 0, "the trail must not outlive its number");
    }

    #[test]
    fn the_last_point_dims_the_cell_under_the_number() {
        let mut t = trail_app(true);
        let decay = REWARD_DECAY_TICKS;
        tick(&mut t, CELLS as u32 * decay - 1, 2.0); // one tick left of the number
        let alphas: Vec<f32> = (0..CELLS).map(|i| alpha(&t, i)).collect();
        assert!(
            alphas[1..].iter().all(|a| *a < 0.01),
            "everything behind the number is gone by then: {alphas:?}"
        );
        assert!(
            alphas[0] < TRAIL_MAX_ALPHA / 2.0,
            "the cell under the number is on its way out: {alphas:?}"
        );
    }
}
