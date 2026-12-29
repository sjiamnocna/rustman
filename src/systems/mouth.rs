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

/// Advance the chew angle by `delta` seconds and wrap it into one turn.
///
/// The chew only needs the elapsed time as a phase, so it must not be derived
/// from the absolute clock: `sin(elapsed * 7 Hz)` keeps growing, and `f32`
/// seconds stop resolving it on a long session — after ten hours one step of the
/// clock already jumps the angle by ~10°, after a day by ~20°, and the chomp
/// turns into visible stepping instead of a swing.
fn advance_chew_phase(phase: f32, delta_secs: f32) -> f32 {
    (phase + delta_secs * PACMAN_CHEW_HZ * TAU).rem_euclid(TAU)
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
        cache.chew_phase = advance_chew_phase(cache.chew_phase, time.delta_secs());
        PACMAN_MOUTH_CENTER_RAD + PACMAN_MOUTH_SWING_RAD * cache.chew_phase.sin()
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

#[cfg(test)]
mod tests {
    use super::*;

    /// One chew period brings the angle back where it started.
    #[test]
    fn a_chew_period_returns_the_phase() {
        let phase = advance_chew_phase(0.0, 1.0 / PACMAN_CHEW_HZ);
        assert!(
            phase.min(TAU - phase) < 1e-3,
            "expected a full turn, got {phase}"
        );
    }

    /// The angle stays inside one turn and keeps matching an f64 clock however
    /// long the session runs; `sin(f32 elapsed)` would drift away instead.
    #[test]
    fn the_phase_stays_wrapped_and_on_time_over_a_long_session() {
        let frame = 1.0 / 60.0;
        let frames = 600_000; // ~2.8 h of chomping
        let mut phase = 0.0f32;
        for i in 0..frames {
            phase = advance_chew_phase(phase, frame);
            assert!((0.0..TAU).contains(&phase), "escaped at frame {i}: {phase}");
        }
        let ideal = (frames as f64 * frame as f64 * PACMAN_CHEW_HZ as f64 * std::f64::consts::TAU)
            .rem_euclid(std::f64::consts::TAU) as f32;
        let drift = (phase - ideal).abs().min(TAU - (phase - ideal).abs());
        assert!(drift < 0.05, "drifted {drift} rad over {frames} frames");
    }
}
