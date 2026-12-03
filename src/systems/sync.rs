use bevy::prelude::*;

use crate::components::{BorderBrick, DotTile, GridPos, MonsterSprite, PlayerSprite, WallTile};
use crate::constants::TICK_SECS;
use crate::layout::{grid_to_world, layout_scale, smoothstep};
use crate::resources::{BoardLayout, BoardView, GameRes, PlayerMotion};

pub fn sync_static_tiles(
    game: Res<GameRes>,
    layout: Res<BoardLayout>,
    mut q: Query<(&GridPos, &mut Transform), Or<(With<WallTile>, With<BorderBrick>)>>,
) {
    let w = game.0.current_map.width;
    let h = game.0.current_map.height;
    let tile = layout.tile;
    let s = layout_scale(tile);

    for (grid, mut tf) in &mut q {
        let p = grid_to_world(grid.x, grid.y, w, h, tile);
        tf.translation = Vec3::new(p.x, p.y, tf.translation.z);
        tf.scale = s;
    }
}

pub fn sync_dynamic_sprites(
    game: Res<GameRes>,
    layout: Res<BoardLayout>,
    motion: Res<PlayerMotion>,
    board: Option<Res<BoardView>>,
    mut sprites: ParamSet<(
        Query<(&GridPos, &mut Transform, &mut Visibility), With<DotTile>>,
        Query<&mut Transform, With<MonsterSprite>>,
    )>,
) {
    let Some(board) = board.as_ref() else {
        return;
    };
    let w = game.0.current_map.width;
    let h = game.0.current_map.height;
    let tile = layout.tile;
    let s = layout_scale(tile);

    for (grid, mut tf, mut vis) in sprites.p0().iter_mut() {
        let linger_until_arrival = motion
            .pending_dot_hide
            .is_some_and(|(dx, dy)| dx == grid.x && dy == grid.y && motion.progress < 1.0);
        let visible = game.0.current_map.has_dot(grid.x, grid.y) || linger_until_arrival;
        *vis = if visible {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        if visible {
            let p = grid_to_world(grid.x, grid.y, w, h, tile);
            tf.translation = Vec3::new(p.x, p.y, tf.translation.z);
            tf.scale = s;
        }
    }

    for (i, e) in board.monsters.iter().enumerate() {
        if let Some(m) = game.0.monsters.get(i)
            && let Ok(mut t) = sprites.p1().get_mut(*e)
        {
            let p = grid_to_world(m.x, m.y, w, h, tile);
            t.translation = Vec3::new(p.x, p.y, 2.0);
            t.scale = s;
        }
    }
}

pub fn interpolate_player(
    time: Res<Time>,
    game: Res<GameRes>,
    layout: Res<BoardLayout>,
    board: Option<Res<BoardView>>,
    mut motion: ResMut<PlayerMotion>,
    mut q_player: Query<&mut Transform, With<PlayerSprite>>,
) {
    let Some(board) = board.as_ref() else {
        return;
    };
    let w = game.0.current_map.width;
    let h = game.0.current_map.height;
    let tile = layout.tile;
    let s = layout_scale(tile);

    motion.progress = (motion.progress + time.delta_secs() / TICK_SECS).min(1.0);
    if motion.progress >= 1.0 {
        motion.pending_dot_hide = None;
    }
    let u = smoothstep(motion.progress);

    let p0 = grid_to_world(motion.from.0, motion.from.1, w, h, tile);
    let p1 = grid_to_world(motion.to.0, motion.to.1, w, h, tile);
    let p = p0.lerp(p1, u);

    if let Ok(mut t) = q_player.get_mut(board.player) {
        t.translation = Vec3::new(p.x, p.y, 3.0);
        t.scale = s;
    }
}
