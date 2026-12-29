//! Map domain: grid types, file loading, and compile-time baked pack.

mod baked;
mod loader;
mod types;

pub use baked::{BAKED_MAPS_TXT, load_baked_maps};
pub use loader::{MapLoadError, load_maps_from_file, load_maps_from_str};
pub use types::{Cell, GameMap, MIN_MONSTER_SPAWN_DISTANCE, StartPos, WalkableGrid};
