use std::f32::consts::TAU;

use bevy::prelude::*;
use rustman::{gameplay::Game, movement::Direction};

use crate::components::{MonsterMouthCell, PlayerSprite};
use crate::constants::{
    MONSTER_MOUTH_SWEEP_HZ, PACMAN_CHEW_HZ, PACMAN_MOUTH_CENTER_RAD, PACMAN_MOUTH_CLOSED_RAD,
    PACMAN_MOUTH_QUANT, PACMAN_MOUTH_SWING_RAD,
};
use crate::meshes::{mouth_rotation_z, pacman_mesh};
use crate::resources::{GameRes, MonsterMouthPalette, PacmanMouthCache, PlayerMotion};

pub fn blink_monster_mouths(
    time: Res<Time>,
    palette: Option<ResMut<MonsterMouthPalette>>,
    mut q: Query<(&MonsterMouthCell, &mut MeshMaterial2d<ColorMaterial>)>,
) {
    let Some(mut palette) = palette else {
        return;
    };
    let step = (time.elapsed_secs() * MONSTER_MOUTH_SWEEP_HZ).floor() as i32;
    let lit = step.rem_euclid(6) as u8;
    if lit == palette.last_lit {
        return;
    }
    palette.last_lit = lit;
    let lit_h = palette.lit.clone();
    let dim_h = palette.dim.clone();
    for (cell, mut mat) in &mut q {
        mat.0 = if cell.0 == lit {
            lit_h.clone()
        } else {
            dim_h.clone()
        };
    }
}

/// Facing for the sprite: along the current slide, else last committed move direction.
pub fn player_facing(game: &Game, motion: &PlayerMotion) -> Direction {
    let dx = motion.to.0 - motion.from.0;
    let dy = motion.to.1 - motion.from.1;
    match (dx.signum(), dy.signum()) {
        (1, 0) => Direction::Right,
        (-1, 0) => Direction::Left,
        (0, -1) => Direction::Up,
        (0, 1) => Direction::Down,
        _ => game.player.direction,
    }
}

pub fn update_pacman_mouth(
    time: Res<Time>,
    game: Res<GameRes>,
    motion: Res<PlayerMotion>,
    mut cache: ResMut<PacmanMouthCache>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut q: Query<(&Mesh2d, &mut Transform), With<PlayerSprite>>,
) {
    let chomping_dot = motion.from != motion.to
        && motion
            .pending_dot_hide
            .is_some_and(|(x, y)| x == motion.to.0 && y == motion.to.1);

    let mouth_open = if chomping_dot {
        let chew = (time.elapsed_secs() * PACMAN_CHEW_HZ * TAU).sin();
        PACMAN_MOUTH_CENTER_RAD + PACMAN_MOUTH_SWING_RAD * chew
    } else {
        PACMAN_MOUTH_CLOSED_RAD
    };

    let Ok((mesh2d, mut tf)) = q.single_mut() else {
        return;
    };

    let quant = (mouth_open / PACMAN_MOUTH_QUANT).round() as i32;
    if cache.last_quant != Some(quant) {
        if let Some(mut m) = meshes.get_mut(&mesh2d.0) {
            *m = pacman_mesh(mouth_open);
        }
        cache.last_quant = Some(quant);
    }
    tf.rotation = Quat::from_rotation_z(mouth_rotation_z(player_facing(&game.0, &motion)));
}
