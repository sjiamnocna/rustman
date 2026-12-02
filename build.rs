//! Bake `maps/maps.txt` into the binary at compile time.
//!
//! Source maps stay as plain text for editing; `cargo build` copies them into
//! `$OUT_DIR` and the crate `include_str!`s that file. Missing or empty maps
//! fail the build.

use std::{
    env, fs,
    path::{Path, PathBuf},
};

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let src = manifest_dir.join("maps").join("maps.txt");
    println!("cargo:rerun-if-changed={}", src.display());

    let text = fs::read_to_string(&src).unwrap_or_else(|e| {
        panic!(
            "rustman build: cannot read map pack {}: {e}\n\
             Edit maps under maps/maps.txt — they are baked into the binary.",
            src.display()
        );
    });
    if text.trim().is_empty() {
        panic!("rustman build: {} is empty", src.display());
    }
    if !text.contains('O') || !text.contains('-') {
        panic!(
            "rustman build: {} does not look like a map pack (expected walls O and dots -)",
            src.display()
        );
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let dest = out_dir.join("baked_maps.txt");
    write_if_changed(&dest, &text);

    // Tiny metadata for logs / debugging baked content.
    let meta = out_dir.join("baked_maps_meta.txt");
    let meta_body = format!(
        "source={}\nbytes={}\nlevels≈{}\n",
        src.display(),
        text.len(),
        text.lines().filter(|l| *l == "---").count() + 1
    );
    write_if_changed(&meta, &meta_body);
}

fn write_if_changed(path: &Path, contents: &str) {
    let prev = fs::read_to_string(path).ok();
    if prev.as_deref() != Some(contents) {
        fs::write(path, contents).unwrap_or_else(|e| {
            panic!("rustman build: cannot write {}: {e}", path.display());
        });
    }
}
