//! Bake `maps/maps.txt` into the binary at compile time.
//!
//! **Before** any object code is linked with maps, every level in the pack is
//! playability-checked with the same validator as the game (reachable dots,
//! monster spacing, safe exit before first contact, equal sizes, …).
//! One bad level fails the whole build — nothing gets embedded.

// Shared with the game crate; build only needs parse + validate.
#[allow(dead_code)]
#[path = "src/map/types.rs"]
mod types;

#[allow(dead_code)]
#[path = "src/map/loader.rs"]
mod loader;

use std::{
    env, fs,
    path::{Path, PathBuf},
};

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let src = manifest_dir.join("maps").join("maps.txt");
    println!("cargo:rerun-if-changed={}", src.display());
    println!(
        "cargo:rerun-if-changed={}",
        manifest_dir.join("src/map/loader.rs").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        manifest_dir.join("src/map/types.rs").display()
    );

    let text = fs::read_to_string(&src).unwrap_or_else(|e| {
        panic!(
            "rustman build: cannot read map pack {}: {e}\n\
             Edit maps under maps/maps.txt — they are validated then baked.",
            src.display()
        );
    });
    if text.trim().is_empty() {
        panic!("rustman build: {} is empty", src.display());
    }

    // Validate EVERY level before writing OUT_DIR / allowing the crate to compile
    // with embedded maps. Failure → compile error, no bake.
    let maps = loader::load_maps_from_str(&text).unwrap_or_else(|e| {
        panic!(
            "rustman build: refusing to compile — a level is not playable.\n\
             Fix maps/maps.txt (each level is checked before bake).\n\
             file: {}\n\
             {e}",
            src.display()
        );
    });

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    write_if_changed(&out_dir.join("baked_maps.txt"), &text);

    let mut meta = String::new();
    meta.push_str(&format!("source={}\n", src.display()));
    meta.push_str(&format!("bytes={}\n", text.len()));
    meta.push_str(&format!("levels_validated={}\n", maps.len()));
    for (i, m) in maps.iter().enumerate() {
        meta.push_str(&format!(
            "level[{}/{}] name={:?} size={}x{} dots={} monsters={} status=ok\n",
            i + 1,
            maps.len(),
            m.name,
            m.width,
            m.height,
            m.dots_remaining,
            m.monster_starts.len().max(m.monster_count.max(0) as usize)
        ));
    }
    write_if_changed(&out_dir.join("baked_maps_meta.txt"), &meta);
}

fn write_if_changed(path: &Path, contents: &str) {
    let prev = fs::read_to_string(path).ok();
    if prev.as_deref() != Some(contents) {
        fs::write(path, contents).unwrap_or_else(|e| {
            panic!("rustman build: cannot write {}: {e}", path.display());
        });
    }
}
