use bevy::prelude::*;

use crate::board::rebuild_board;
use crate::components::BoardEntity;
use crate::resources::{
    BoardAssets, BoardLayout, GameRes, LevelPauseTicks, PacmanMouthCache, PlayerMotion,
};

pub fn game_fixed_tick(
    mut commands: Commands,
    mut game: ResMut<GameRes>,
    mut pause: ResMut<LevelPauseTicks>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut board_assets: ResMut<BoardAssets>,
    mut mouth_cache: ResMut<PacmanMouthCache>,
    layout: Res<BoardLayout>,
    mut motion: ResMut<PlayerMotion>,
    q_board: Query<Entity, With<BoardEntity>>,
) {
    let now = std::time::Instant::now();

    if pause.0 > 0 {
        pause.0 -= 1;
        if pause.0 == 0 {
            let next = game.0.current_level + 1;
            game.0.load_level(next);
            rebuild_board(
                &mut commands,
                &mut meshes,
                &mut materials,
                &mut images,
                &mut board_assets,
                &game.0,
                layout.tile,
                &q_board,
                &mut motion,
                &mut mouth_cache,
            );
        }
        return;
    }

    if game.0.game_over || game.0.won {
        return;
    }

    let prev_x = game.0.player.x;
    let prev_y = game.0.player.y;

    game.0.update(now);

    let cx = game.0.player.x;
    let cy = game.0.player.y;
    let manhattan = (cx - prev_x).abs() + (cy - prev_y).abs();
    if manhattan > 1 {
        motion.pending_dot_hide = None;
        motion.from = (cx, cy);
        motion.to = (cx, cy);
        motion.progress = 1.0;
    } else if cx != prev_x || cy != prev_y {
        motion.from = (prev_x, prev_y);
        motion.to = (cx, cy);
        motion.progress = 0.0;
        motion.pending_dot_hide = if game.0.dot_eaten {
            Some((cx, cy))
        } else {
            None
        };
    } else {
        motion.pending_dot_hide = None;
        motion.from = (cx, cy);
        motion.to = (cx, cy);
        motion.progress = 1.0;
    }

    if game.0.level_completed {
        game.0.level_completed = false;
        if game.0.current_level + 1 >= game.0.maps.len() {
            game.0.won = true;
        } else {
            pause.0 = 2;
        }
    }
}
