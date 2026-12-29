//! Streak feedback: the bolt of light along a long run, and the number it drops.
//!
//! A finished run (`Game::finished_streaks`) plays as a bolt: it crosses the run
//! from the first dot eaten to the last, easing in and out, and lights a cell as
//! it arrives. On the last cell it strikes — the number lying there turns from
//! grey into this level's dot colour and becomes a real pick-up — and then the lit
//! trail drains back into the number and goes. The number only starts its
//! countdown at the strike, through `Game::drop_reward`.

use bevy::prelude::*;
use bevy::sprite::Text2d;
use bevy::text::{FontSize, FontSource};
use bevy::time::Real;
use rustman::dot_tokens::{resolve_dot_token, token_average_color};
use rustman::map::GameMap;

use crate::components::{BoardEntity, StreakNumber, StreakNumberFill, StreakTrail};
use crate::constants::REF_TILE;
use crate::font::GameFont;
use crate::layout::{grid_to_world, layout_scale};
use crate::resources::{BoardAssets, BoardLayout, GameRes};

/// Lit tint of the bolt: a warm gold, distinct from the pellet colour but
/// related to it.
const TRAIL: Color = Color::srgb(1.0, 0.78, 0.12);
const TRAIL_MAX_ALPHA: f32 = 0.45;
/// Seconds the bolt spends on each cell of a run, and the bounds it is kept in so
/// short and long runs both read at a glance.
const BOLT_CELL_SECS: f32 = 0.055;
const BOLT_MIN_SECS: f32 = 0.35;
const BOLT_MAX_SECS: f32 = 1.0;
/// Seconds the lit trail takes to drain into the number after the strike.
const BOLT_DRAIN_SECS: f32 = 0.5;

/// Outline of the number: dark, so it reads against the gold trail underneath.
const OUTLINE: Color = Color::srgb(0.06, 0.05, 0.10);
/// The number before the bolt charges it: grey, so it reads as not yet earnable.
const INACTIVE: Color = Color::srgb(0.62, 0.62, 0.66);
/// Pellet colour used when a level has no baked dot token.
const PELLET: Color = Color::srgb(0.95, 0.95, 0.6);
/// Halo drawn behind the glyph: a scaled-up copy reads as an outline.
const OUTLINE_SCALE: f32 = 1.28;

/// Turn freshly finished runs into bolts and the numbers they charge.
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
    let spawned_at = time.elapsed_secs_f64();
    let tint = dot_tint(&game.0.current_map);

    let trail_mesh = meshes.add(Rectangle::new(REF_TILE * 0.9, REF_TILE * 0.9));
    board_assets.meshes.push(trail_mesh.clone());

    for streak in streaks {
        let cells = streak.cells.len();
        let sweep = (cells as f32 * BOLT_CELL_SECS).clamp(BOLT_MIN_SECS, BOLT_MAX_SECS);
        for (i, (x, y)) in streak.cells.iter().enumerate() {
            let pos = grid_to_world(*x, *y, w, h, tile);
            let material = materials.add(ColorMaterial::from_color(TRAIL.with_alpha(0.0)));
            board_assets.materials.push(material.clone());
            commands.spawn((
                BoardEntity,
                StreakTrail {
                    spawned_at,
                    index: i,
                    cells,
                    sweep,
                    drain: BOLT_DRAIN_SECS,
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
        commands
            .spawn((
                BoardEntity,
                StreakNumber {
                    run: streak,
                    spawned_at,
                    sweep,
                    armed: false,
                    tint,
                },
                Transform::from_xyz(pos.x, pos.y, 1.2).with_scale(scale),
            ))
            .with_children(|parent| {
                parent.spawn((
                    Text2d::new(""),
                    number_font(font),
                    TextColor(OUTLINE),
                    Transform::from_xyz(0.0, 0.0, 0.0).with_scale(Vec3::splat(OUTLINE_SCALE)),
                ));
                parent.spawn((
                    StreakNumberFill,
                    Text2d::new(""),
                    number_font(font),
                    TextColor(INACTIVE),
                    Transform::from_xyz(0.0, 0.0, 0.1),
                ));
            });
    }
}

/// Light each cell of the run as the bolt reaches it, then drain the lit trail
/// into the number and take the cells away.
pub fn animate_streak_trails(
    mut commands: Commands,
    // Real time: the virtual clock is paused in snapshot mode and would freeze the
    // bolt before anything becomes visible.
    time: Res<Time<Real>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    trails: Query<(Entity, &StreakTrail, &MeshMaterial2d<ColorMaterial>)>,
) {
    let now = time.elapsed_secs_f64();
    for (entity, trail, material) in &trails {
        // The age is a difference of two absolute clock readings, so it is taken
        // in f64 and only then narrowed to the f32 the animation math wants.
        let age = (now - trail.spawned_at) as f32;
        if age >= trail.sweep + trail.drain {
            commands.entity(entity).despawn();
            materials.remove(&material.0);
            continue;
        }
        let alpha = TRAIL_MAX_ALPHA * lit_share(trail, age) * drain_share(trail, age);
        if let Some(mut material) = materials.get_mut(&material.0) {
            material.color = TRAIL.with_alpha(alpha);
        }
    }
}

/// Charge the number with the bolt, then follow it once it is on the board.
///
/// Before the strike the glyph is grey and shows the cells the bolt has lit so
/// far; the strike itself drops the reward (starting its countdown) and paints the
/// glyph. After that the glyph tracks what the number is still worth, and a number
/// the player took — or one that counted down to nothing — takes the glyph away.
pub fn sync_streak_numbers(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut game: ResMut<GameRes>,
    mut numbers: Query<(Entity, &mut StreakNumber)>,
    children: Query<&Children>,
    mut labels: Query<&mut Text2d>,
    mut fills: Query<&mut TextColor, With<StreakNumberFill>>,
) {
    let now = time.elapsed_secs_f64();
    for (entity, mut number) in &mut numbers {
        if !number.armed {
            let cells = number.run.cells.len();
            let swept = swept_cells(cells, (now - number.spawned_at) as f32, number.sweep);
            if swept < cells as f32 {
                relabel(&children, &mut labels, entity, charge_label(swept));
                continue;
            }
            // The bolt landed: the number is real from here on, and its countdown
            // starts now rather than when the run ended.
            game.0.drop_reward(&number.run);
            number.armed = true;
            if let Ok(kids) = children.get(entity) {
                for child in kids.iter() {
                    if let Ok(mut color) = fills.get_mut(child) {
                        color.0 = number.tint;
                    }
                }
            }
            relabel(
                &children,
                &mut labels,
                entity,
                number.run.points.to_string(),
            );
            continue;
        }
        match game.0.rewards.iter().find(|r| r.id == number.run.id) {
            Some(reward) => relabel(&children, &mut labels, entity, reward.points.to_string()),
            None => commands.entity(entity).despawn(),
        }
    }
}

/// How much of this cell the bolt has lit: `0` ahead of the front, `1` behind it,
/// and the cell the front is crossing ramps between the two.
fn lit_share(trail: &StreakTrail, age: f32) -> f32 {
    let swept = swept_cells(trail.cells, age, trail.sweep);
    (swept - trail.index as f32).clamp(0.0, 1.0)
}

/// How far the bolt has crossed the run, in cells, `age` seconds in.
fn swept_cells(cells: usize, age: f32, sweep: f32) -> f32 {
    cells as f32 * ease_in_out((age / sweep).clamp(0.0, 1.0))
}

/// How much of this cell's light is left while the trail drains into the number:
/// the first dot eaten goes first, the cell under the number last.
fn drain_share(trail: &StreakTrail, age: f32) -> f32 {
    let cells = trail.cells as f32;
    let drained = ((age - trail.sweep) / trail.drain).clamp(0.0, 1.0) * cells;
    ((trail.index as f32 + 1.0) - drained).clamp(0.0, 1.0)
}

/// Smoothstep: the bolt starts gently, races through the middle of the run and
/// lands gently, so the cells light up at an easing pace instead of a metronome.
fn ease_in_out(p: f32) -> f32 {
    p * p * (3.0 - 2.0 * p)
}

/// The value a charging number shows: the cells the bolt has touched, from one to
/// the run's full length — never past it.
fn charge_label(front: f32) -> String {
    (front.ceil().max(0.0) as i32).to_string()
}

/// Write `label` into every glyph child of the number (the outline and the fill).
fn relabel(
    children: &Query<&Children>,
    labels: &mut Query<&mut Text2d>,
    number: Entity,
    label: String,
) {
    let Ok(kids) = children.get(number) else {
        return;
    };
    for child in kids.iter() {
        if let Ok(mut text) = labels.get_mut(child)
            && text.0 != label
        {
            text.0.clone_from(&label);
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
    use rustman::gameplay::{FinishedStreak, Game};
    use rustman::map::load_baked_maps;
    use std::time::Duration;

    const STREAK: u32 = 4;
    /// A run of eight dots, sweeping for the whole [`SWEEP`].
    const CELLS: usize = 8;
    const SWEEP: f32 = 0.8;
    /// The colour the number takes at the strike; nothing like the grey it starts in.
    const TINT: Color = Color::srgb(0.0, 1.0, 0.0);

    struct Stage {
        app: App,
        /// One trail cell per position in the run, with its own material.
        cells: Vec<(Entity, Handle<ColorMaterial>)>,
        number: Entity,
        fill: Entity,
    }

    fn stage() -> Stage {
        let mut app = App::new();
        app.insert_resource(GameRes(
            Game::new(load_baked_maps().unwrap(), false).unwrap(),
        ));
        app.insert_resource(Time::<Real>::default());
        let mut materials = Assets::<ColorMaterial>::default();
        app.add_systems(Update, (animate_streak_trails, sync_streak_numbers));
        let mut cells = Vec::new();
        for index in 0..CELLS {
            let material = materials.add(ColorMaterial::from_color(TRAIL.with_alpha(0.0)));
            let cell = app
                .world_mut()
                .spawn((
                    StreakTrail {
                        spawned_at: 0.0,
                        index,
                        cells: CELLS,
                        sweep: SWEEP,
                        drain: BOLT_DRAIN_SECS,
                    },
                    MeshMaterial2d(material.clone()),
                ))
                .id();
            cells.push((cell, material));
        }
        app.insert_resource(materials);

        let run = FinishedStreak {
            cells: (0..CELLS).map(|i| (i as i32, 0)).collect(),
            points: CELLS as i32,
            id: STREAK,
        };
        let mut fill = Entity::PLACEHOLDER;
        let number = app
            .world_mut()
            .spawn((
                StreakNumber {
                    run,
                    spawned_at: 0.0,
                    sweep: SWEEP,
                    armed: false,
                    tint: TINT,
                },
                Transform::default(),
            ))
            .with_children(|parent| {
                parent.spawn((Text2d::new(""), TextFont::default(), TextColor(OUTLINE)));
                fill = parent
                    .spawn((
                        StreakNumberFill,
                        Text2d::new(""),
                        TextFont::default(),
                        TextColor(INACTIVE),
                    ))
                    .id();
            })
            .id();
        Stage {
            app,
            cells,
            number,
            fill,
        }
    }

    fn advance(stage: &mut Stage, secs: f32) {
        stage
            .app
            .world_mut()
            .resource_mut::<Time<Real>>()
            .advance_by(Duration::from_secs_f32(secs));
        stage.app.update();
    }

    fn cell_alive(stage: &Stage, index: usize) -> bool {
        stage
            .app
            .world()
            .get::<StreakTrail>(stage.cells[index].0)
            .is_some()
    }

    fn alpha(stage: &Stage, index: usize) -> f32 {
        let materials = stage.app.world().resource::<Assets<ColorMaterial>>();
        materials
            .get(&stage.cells[index].1)
            .expect("a live cell keeps its material")
            .color
            .to_srgba()
            .alpha
    }

    fn label(stage: &Stage) -> String {
        stage
            .app
            .world()
            .get::<Text2d>(stage.fill)
            .expect("the glyph is still there")
            .0
            .clone()
    }

    fn fill_color(stage: &Stage) -> Color {
        stage
            .app
            .world()
            .get::<TextColor>(stage.fill)
            .expect("the glyph is still there")
            .0
    }

    fn rewards(stage: &Stage) -> Vec<rustman::gameplay::StreakReward> {
        stage.app.world().resource::<GameRes>().0.rewards.clone()
    }

    #[test]
    fn the_bolt_eases_the_cells_on_in_order() {
        let mut s = stage();
        // A quarter into the sweep, smoothstep has covered an eighth of the run:
        // the second cell is barely warming up where linear timing would already
        // have finished it, and the third is untouched.
        advance(&mut s, 0.25 * SWEEP);
        assert!(
            (alpha(&s, 0) - TRAIL_MAX_ALPHA).abs() < 0.01,
            "the first cell is lit once the bolt has passed it"
        );
        assert!(
            alpha(&s, 1) > 0.0 && alpha(&s, 1) < TRAIL_MAX_ALPHA * 0.5,
            "the bolt starts gently, got {}",
            alpha(&s, 1)
        );
        assert_eq!(alpha(&s, 2), 0.0, "the third cell is still dark");

        // Late in the sweep it accelerates again and nearly reaches the end.
        advance(&mut s, 0.65 * SWEEP);
        assert!(
            alpha(&s, CELLS - 1) > TRAIL_MAX_ALPHA * 0.6,
            "the bolt lands gently, got {}",
            alpha(&s, CELLS - 1)
        );

        advance(&mut s, 0.1 * SWEEP);
        for index in 0..CELLS {
            assert!(
                (alpha(&s, index) - TRAIL_MAX_ALPHA).abs() < 0.01,
                "cell {index} is fully lit at the strike"
            );
        }
    }

    #[test]
    fn the_number_charges_grey_and_turns_real_at_the_strike() {
        let mut s = stage();
        advance(&mut s, 0.5 * SWEEP);
        assert_eq!(
            label(&s),
            "4",
            "the glyph counts the cells the bolt has lit"
        );
        assert_eq!(
            fill_color(&s),
            INACTIVE,
            "a charging number is grey, not gold"
        );
        assert!(rewards(&s).is_empty(), "nothing to eat before the strike");

        advance(&mut s, 0.5 * SWEEP);
        assert_eq!(
            label(&s),
            CELLS.to_string(),
            "the glyph is worth the whole run"
        );
        assert_eq!(fill_color(&s), TINT, "the strike paints the number");
        let rewards = rewards(&s);
        assert_eq!(rewards.len(), 1, "the strike drops the pick-up");
        assert_eq!((rewards[0].points, rewards[0].id), (CELLS as i32, STREAK));
        assert_eq!(rewards[0].age, 0, "the countdown starts at the strike");
    }

    #[test]
    fn the_lit_trail_drains_into_the_number_and_goes() {
        let mut s = stage();
        advance(&mut s, SWEEP);
        assert!(cell_alive(&s, 0), "the trail is whole at the strike");

        advance(&mut s, BOLT_DRAIN_SECS / 2.0);
        assert_eq!(alpha(&s, 0), 0.0, "the first dot eaten drains first");
        assert!(
            (alpha(&s, CELLS - 1) - TRAIL_MAX_ALPHA).abs() < 0.01,
            "the cell under the number holds its light longest"
        );

        advance(&mut s, BOLT_DRAIN_SECS);
        for index in 0..CELLS {
            assert!(!cell_alive(&s, index), "the drained trail is gone");
        }
        assert!(label(&s) == CELLS.to_string(), "the number stays behind");
    }

    #[test]
    fn a_number_taken_at_once_does_not_linger() {
        let mut s = stage();
        advance(&mut s, SWEEP);
        assert_eq!(rewards(&s).len(), 1);
        s.app
            .world_mut()
            .resource_mut::<GameRes>()
            .0
            .rewards
            .clear();
        advance(&mut s, 0.05);
        assert!(
            s.app.world().get::<StreakNumber>(s.number).is_none(),
            "a number the player already holds leaves the board"
        );
    }
}
