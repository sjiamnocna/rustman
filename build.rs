//! Bake maps + dot tokens into the binary at compile time.
//!
//! `dotToken:` values are **relative paths under `maps/`** (e.g. `tokens/logo.bmp`).
//! Each referenced file is decoded, placed on a transparent canvas (alpha margin),
//! and embedded as compact RGBA.

#[allow(dead_code)]
#[path = "src/map/types.rs"]
mod types;

#[allow(dead_code)]
#[path = "src/map/loader/mod.rs"]
mod loader;

#[path = "build_support/mod.rs"]
mod build_support;

use std::{collections::BTreeSet, env, fs, path::PathBuf};

use build_support::{emit_baked_tokens_rs, write_if_changed};

const DEFAULT_TOKEN_PATH: &str = "tokens/default.bmp";

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let maps_dir = manifest_dir.join("maps");
    let maps_path = maps_dir.join("maps.txt");
    let tokens_dir = maps_dir.join("tokens");
    let loader_dir = manifest_dir.join("src/map/loader");

    println!("cargo:rerun-if-changed={}", maps_path.display());
    println!("cargo:rerun-if-changed={}", tokens_dir.display());
    println!(
        "cargo:rerun-if-changed={}",
        manifest_dir.join("src/map/types.rs").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        loader_dir.join("mod.rs").display()
    );
    if loader_dir.is_dir() {
        for ent in fs::read_dir(&loader_dir).into_iter().flatten().flatten() {
            println!("cargo:rerun-if-changed={}", ent.path().display());
        }
    }
    if tokens_dir.is_dir() {
        for ent in fs::read_dir(&tokens_dir).into_iter().flatten().flatten() {
            println!("cargo:rerun-if-changed={}", ent.path().display());
        }
    }

    let text = fs::read_to_string(&maps_path).unwrap_or_else(|e| {
        panic!("rustman build: cannot read {}: {e}", maps_path.display());
    });
    if text.trim().is_empty() {
        panic!("rustman build: {} is empty", maps_path.display());
    }

    let maps = loader::load_maps_from_str(&text).unwrap_or_else(|e| {
        panic!(
            "rustman build: refusing to compile — a level is not playable.\n\
             file: {}\n\
             {e}",
            maps_path.display()
        );
    });

    let mut paths: BTreeSet<String> = BTreeSet::new();
    paths.insert(DEFAULT_TOKEN_PATH.to_string());
    for m in &maps {
        let key = m.dot_token.trim();
        if !key.is_empty() {
            paths.insert(key.replace('\\', "/"));
        }
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    write_if_changed(&out_dir.join("baked_maps.txt"), &text);

    let (token_rs, baked_count) = emit_baked_tokens_rs(&paths, &maps_dir, DEFAULT_TOKEN_PATH);
    write_if_changed(&out_dir.join("baked_tokens.rs"), &token_rs);

    let mut meta = String::new();
    meta.push_str(&format!("source={}\n", maps_path.display()));
    meta.push_str(&format!("levels_validated={}\n", maps.len()));
    meta.push_str(&format!("tokens_baked={baked_count}\n"));
    for (i, m) in maps.iter().enumerate() {
        meta.push_str(&format!(
            "level[{}/{}] name={:?} dotToken={:?} status=ok\n",
            i + 1,
            maps.len(),
            m.name,
            if m.dot_token.is_empty() {
                DEFAULT_TOKEN_PATH
            } else {
                m.dot_token.as_str()
            }
        ));
    }
    write_if_changed(&out_dir.join("baked_maps_meta.txt"), &meta);
}
