//! Maps baked into the binary by `build.rs` from `maps/maps.txt`.

use super::loader::{MapLoadError, load_maps_from_str};
use super::types::GameMap;

/// Raw map-pack text embedded at compile time.
pub const BAKED_MAPS_TXT: &str = include_str!(concat!(env!("OUT_DIR"), "/baked_maps.txt"));

/// Parse and validate the compile-time map pack.
pub fn load_baked_maps() -> Result<Vec<GameMap>, MapLoadError> {
    load_maps_from_str(BAKED_MAPS_TXT)
}
