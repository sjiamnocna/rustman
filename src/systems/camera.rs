use bevy::prelude::*;

use crate::components::MainCamera;
use crate::constants::HUD_HEIGHT;

pub fn spawn_camera(mut commands: Commands) {
    // Shift the view up by half the status bar so the board centers in the
    // area below the bar instead of overlapping it.
    commands.spawn((
        Camera2d,
        MainCamera,
        Transform::from_xyz(0.0, HUD_HEIGHT / 2.0, 0.0),
    ));
}
