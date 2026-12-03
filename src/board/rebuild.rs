//! Despawn board entities, drop asset handles, and respawn from game state.

use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use rustman::gameplay::Game;

use crate::components::BoardEntity;
use crate::layout::compute_tile_for_window;
use crate::resources::{
    BoardAssets, BoardLayout, BoardView, GameRes, MonsterMouthPalette, PacmanMouthCache,
    PlayerMotion,
};

use super::spawn::spawn_board_entities;

pub(crate) fn clear_board_assets(
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ColorMaterial>,
    images: &mut Assets<Image>,
    board_assets: &mut BoardAssets,
) {
    for h in board_assets.meshes.drain(..) {
        meshes.remove(&h);
    }
    for h in board_assets.materials.drain(..) {
        materials.remove(&h);
    }
    for h in board_assets.images.drain(..) {
        images.remove(&h);
    }
}

pub fn rebuild_board(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    materials: &mut ResMut<Assets<ColorMaterial>>,
    images: &mut ResMut<Assets<Image>>,
    board_assets: &mut BoardAssets,
    game: &Game,
    tile: f32,
    q_board: &Query<Entity, With<BoardEntity>>,
    motion: &mut PlayerMotion,
    mouth_cache: &mut PacmanMouthCache,
) {
    for e in q_board.iter() {
        commands.entity(e).despawn();
    }
    commands.remove_resource::<BoardView>();
    commands.remove_resource::<MonsterMouthPalette>();
    clear_board_assets(meshes, materials, images, board_assets);
    mouth_cache.last_quant = None;
    spawn_board_entities(
        commands,
        meshes,
        materials,
        images,
        board_assets,
        game,
        tile,
    );
    let px = game.player.x;
    let py = game.player.y;
    motion.from = (px, py);
    motion.to = (px, py);
    motion.progress = 1.0;
    motion.pending_dot_hide = None;
}

pub fn setup_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut board_assets: ResMut<BoardAssets>,
    windows: Query<&Window, With<PrimaryWindow>>,
    game: Res<GameRes>,
    mut layout: ResMut<BoardLayout>,
    mut motion: ResMut<PlayerMotion>,
) {
    if let Ok(window) = windows.single() {
        layout.tile =
            compute_tile_for_window(window, game.0.current_map.width, game.0.current_map.height);
    }
    let tile = layout.tile;
    let px = game.0.player.x;
    let py = game.0.player.y;
    motion.from = (px, py);
    motion.to = (px, py);
    motion.progress = 1.0;
    motion.pending_dot_hide = None;
    spawn_board_entities(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &mut board_assets,
        &game.0,
        tile,
    );
}
