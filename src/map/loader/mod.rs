//! Text map files: parse, validate, load (`internal/maps/map.go`).

mod bfs;
mod meta;
mod parse;
mod validate;

#[cfg(test)]
mod tests;

use std::{
    fs,
    io::{BufRead, BufReader},
    path::Path,
};

use super::types::GameMap;
use parse::parse_map;
use validate::validate_map;

#[derive(Debug, thiserror::Error)]
pub enum MapLoadError {
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Parse(String),
}

/// Parse a full map pack from an in-memory string (baked binary pack or file contents).
///
/// **Every** level is parsed and playability-validated before the pack is accepted.
pub fn load_maps_from_str(text: &str) -> Result<Vec<GameMap>, MapLoadError> {
    let chunks = split_level_chunks(text);
    let total = chunks.len();
    if total == 0 {
        return Err(MapLoadError::Parse("no maps in pack".into()));
    }

    let mut maps = Vec::with_capacity(total);
    for (i, lines) in chunks.into_iter().enumerate() {
        let level_no = i + 1;
        let m = parse_map(&lines)
            .map_err(|e| MapLoadError::Parse(format!("level {level_no}/{total}: {e}")))?;
        validate_map(&m)
            .map_err(|e| MapLoadError::Parse(format!("level {level_no}/{total}: {e}")))?;
        maps.push(m);
    }

    finish_maps(maps)
}

/// Split a `---` separated pack into non-empty level line buffers.
fn split_level_chunks(text: &str) -> Vec<Vec<String>> {
    let mut chunks = Vec::new();
    let mut current: Vec<String> = Vec::new();
    for line in text.lines() {
        if line == "---" {
            if !current.is_empty() {
                chunks.push(std::mem::take(&mut current));
            }
            continue;
        }
        if !line.is_empty() {
            current.push(line.to_string());
        }
    }
    if !current.is_empty() {
        chunks.push(current);
    }
    chunks
}

pub fn load_maps_from_file(path: impl AsRef<Path>) -> Result<Vec<GameMap>, MapLoadError> {
    let file = fs::File::open(path.as_ref())?;
    let reader = BufReader::new(file);
    let mut maps = Vec::new();
    let mut current_lines: Vec<String> = Vec::new();

    for line in reader.lines() {
        let line = line?;
        if line == "---" {
            if !current_lines.is_empty() {
                let m = parse_map(&current_lines).map_err(MapLoadError::Parse)?;
                validate_map(&m).map_err(MapLoadError::Parse)?;
                maps.push(m);
                current_lines.clear();
            }
            continue;
        }
        if !line.is_empty() {
            current_lines.push(line);
        }
    }

    if !current_lines.is_empty() {
        let m = parse_map(&current_lines).map_err(MapLoadError::Parse)?;
        validate_map(&m).map_err(MapLoadError::Parse)?;
        maps.push(m);
    }

    finish_maps(maps)
}

fn finish_maps(maps: Vec<GameMap>) -> Result<Vec<GameMap>, MapLoadError> {
    if maps.is_empty() {
        return Err(MapLoadError::Parse("no maps in pack".into()));
    }
    if maps.len() > 1 {
        let (fw, fh) = (maps[0].width, maps[0].height);
        for (i, m) in maps.iter().enumerate().skip(1) {
            if m.width != fw || m.height != fh {
                return Err(MapLoadError::Parse(format!(
                    "map {} has different dimensions ({}x{}) than first map ({}x{})",
                    i + 1,
                    m.width,
                    m.height,
                    fw,
                    fh
                )));
            }
        }
    }
    Ok(maps)
}
