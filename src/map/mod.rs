//! Map domain: grid types and file loading.

mod loader;
mod types;

pub use loader::{load_maps_from_file, MapLoadError};
pub use types::{Cell, GameMap, StartPos};
