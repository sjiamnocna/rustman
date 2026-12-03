//! Maps baked into the binary by `build.rs` from `maps/maps.txt`.
//!
//! Playability is enforced at **compile time** (`build.rs` runs the same
//! validator). Runtime parse re-checks so `--map` overrides stay honest.

use super::loader::{MapLoadError, load_maps_from_str};
use super::types::GameMap;

/// Raw map-pack text embedded at compile time (only written after validation).
pub const BAKED_MAPS_TXT: &str = include_str!(concat!(env!("OUT_DIR"), "/baked_maps.txt"));

/// Parse the compile-time map pack (already validated when baked).
pub fn load_baked_maps() -> Result<Vec<GameMap>, MapLoadError> {
    load_maps_from_str(BAKED_MAPS_TXT)
}
