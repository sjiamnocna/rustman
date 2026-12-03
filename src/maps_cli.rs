//! CLI / env map override for local pack testing.

use std::path::PathBuf;

use rustman::map::{GameMap, load_baked_maps, load_maps_from_file};

/// Default: maps baked into the binary. Optional `--map` / `RUSTMAN_MAP` overrides.
pub fn load_game_maps() -> Vec<GameMap> {
    if let Some(path) = resolve_map_override() {
        return load_maps_from_file(&path).unwrap_or_else(|e| {
            eprintln!("rustman: could not load map file {path:?}: {e}");
            std::process::exit(1);
        });
    }
    load_baked_maps().unwrap_or_else(|e| {
        eprintln!("rustman: baked maps failed to parse: {e}");
        std::process::exit(1);
    })
}

fn resolve_map_override() -> Option<PathBuf> {
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if a == "--map" || a == "-m" {
            return args.next().map(PathBuf::from);
        }
        if let Some(rest) = a.strip_prefix("--map=") {
            return Some(PathBuf::from(rest));
        }
    }
    std::env::var_os("RUSTMAN_MAP").map(PathBuf::from)
}
