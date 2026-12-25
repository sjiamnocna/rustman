//! Bevy binary: window, sprites, input. Systems take many params by design.
#![allow(clippy::too_many_arguments, clippy::type_complexity)]

use std::time::Duration;

use bevy::input::InputSystems;
use bevy::prelude::*;
use bevy::winit::{UpdateMode, WinitSettings};
use rustman::gameplay::Game;

mod board;
mod components;
mod constants;
mod font;
mod layout;
mod maps_cli;
mod meshes;
mod resources;
mod snapshot;
mod systems;

use board::setup_scene;
use constants::{REF_TILE, TICK_SECS, settings};
use font::load_game_font;
use layout::update_board_layout;
use maps_cli::load_game_maps;
use resources::{
    BoardAssets, BoardLayout, BrickPanelAssets, GameRes, HudStyleCache, HudTextCache,
    LevelPauseTicks, PacmanMouthCache, PlayerMotion, ScoreboardFlow, ScoreboardTextCache,
};
use systems::{
    animate_streak_trails, blink_monster_mouths, game_fixed_tick, interpolate_player,
    keyboard_input, spawn_camera, spawn_status_hud, spawn_streak_effects, sync_dynamic_sprites,
    sync_scoreboard_ui, sync_static_tiles, sync_status_hud_style, sync_streak_numbers,
    update_pacman_mouth, update_status_hud,
};

fn main() {
    let no_monsters = std::env::args().any(|a| a == "--no-monsters");
    let snapshot_dir = snapshot::dir_from_args();
    let maps = load_game_maps();
    let game = Game::new(maps, no_monsters).expect("non-empty maps");
    let px = game.player.x;
    let py = game.player.y;

    let primary_window = match snapshot_dir {
        Some(_) => snapshot::window(),
        None => Window {
            title: "Rustman — Bevy (Gopucha logic)".into(),
            ..default()
        },
    };

    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(primary_window),
        ..default()
    }))
    .insert_resource(WinitSettings {
        focused_mode: UpdateMode::Continuous,
        unfocused_mode: UpdateMode::reactive_low_power(Duration::from_secs_f32(
            1.0 / settings::TARGET_FPS,
        )),
    })
    .insert_resource(GameRes(game))
    .insert_resource(BoardLayout { tile: REF_TILE })
    .insert_resource(PlayerMotion {
        from: (px, py),
        to: (px, py),
        progress: 1.0,
        pending_dot_hide: None,
    })
    .insert_resource(LevelPauseTicks::default())
    .insert_resource(ScoreboardFlow::default())
    .insert_resource(ScoreboardTextCache::default())
    .insert_resource(BrickPanelAssets::default())
    .insert_resource(PacmanMouthCache::default())
    .insert_resource(HudTextCache::default())
    .insert_resource(HudStyleCache::default())
    .insert_resource(BoardAssets::default())
    .insert_resource(Time::<Fixed>::from_seconds(TICK_SECS as f64))
    .add_systems(
        Startup,
        (spawn_camera, load_game_font, setup_scene, spawn_status_hud).chain(),
    )
    .add_systems(PreUpdate, keyboard_input.after(InputSystems))
    .add_systems(FixedUpdate, game_fixed_tick)
    .add_systems(
        Update,
        (
            update_board_layout,
            sync_static_tiles
                .run_if(resource_changed::<BoardLayout>)
                .after(update_board_layout),
            sync_dynamic_sprites.after(update_board_layout),
            interpolate_player.after(sync_dynamic_sprites),
            update_pacman_mouth.after(interpolate_player),
            blink_monster_mouths.after(update_pacman_mouth),
            spawn_streak_effects.after(update_board_layout),
            animate_streak_trails.after(spawn_streak_effects),
            sync_streak_numbers.after(spawn_streak_effects),
            update_status_hud.after(update_board_layout),
            sync_status_hud_style.after(update_board_layout),
            sync_scoreboard_ui.after(update_board_layout),
        ),
    );

    if let Some(dir) = snapshot_dir {
        app.add_plugins(snapshot::SnapshotPlugin::new(dir));
    }

    app.run();
}
