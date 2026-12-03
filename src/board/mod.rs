//! Board entity lifecycle: spawn, rebuild, and startup scene setup.

mod rebuild;
mod spawn;

pub use rebuild::{rebuild_board, setup_scene};
