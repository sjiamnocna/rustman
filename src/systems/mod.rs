//! Bevy schedules: input, simulation tick, sprite sync, HUD, and camera.

mod camera;
mod hud;
mod input;
mod mouth;
mod overlays;
mod sync;
mod tick;

pub use camera::spawn_camera;
pub use hud::{spawn_status_hud, update_status_hud};
pub use input::keyboard_input;
pub use mouth::{blink_monster_mouths, update_pacman_mouth};
pub use overlays::{sync_restart_prompt_ui, sync_scoreboard_ui};
pub use sync::{interpolate_player, sync_dynamic_sprites, sync_static_tiles};
pub use tick::game_fixed_tick;
