//! Map header fields (`name:`, `dotToken:`, spawn lists, …).

use std::path::Path;

use super::super::types::StartPos;

pub struct MapMeta {
    pub name: String,
    pub material: String,
    pub dot_token: String,
    pub monster_count: i32,
    pub monster_count_set: bool,
    pub speed_modifier: f64,
    pub player_start: Option<StartPos>,
    pub monster_starts: Vec<StartPos>,
}

impl Default for MapMeta {
    fn default() -> Self {
        Self {
            name: String::new(),
            material: String::new(),
            dot_token: String::new(),
            monster_count: 1,
            monster_count_set: false,
            speed_modifier: 1.0,
            player_start: None,
            monster_starts: Vec::new(),
        }
    }
}

pub fn parse_map_meta_line(line: &str) -> Option<(&str, &str)> {
    let trimmed = line.trim();
    if let Some(idx) = trimmed.find(':') {
        return Some((trimmed[..idx].trim(), trimmed[idx + 1..].trim()));
    }
    if let Some(idx) = trimmed.find('=') {
        return Some((trimmed[..idx].trim(), trimmed[idx + 1..].trim()));
    }
    None
}

pub fn apply_meta(meta: &mut MapMeta, key: &str, value: &str) -> Result<(), String> {
    if key.eq_ignore_ascii_case("name") {
        meta.name = value.to_string();
        return Ok(());
    }
    if key.eq_ignore_ascii_case("material") {
        meta.material = value.to_string();
        return Ok(());
    }
    if key.eq_ignore_ascii_case("dottoken") || key.eq_ignore_ascii_case("dot_token") {
        meta.dot_token = normalize_dot_token_path(value)?;
        return Ok(());
    }
    if key.eq_ignore_ascii_case("playerstart") {
        meta.player_start = Some(parse_start_pair(value)?);
        return Ok(());
    }
    if key.eq_ignore_ascii_case("monsterstart") || key.eq_ignore_ascii_case("monsterstarts") {
        meta.monster_starts.extend(parse_start_list(value)?);
        return Ok(());
    }
    if key.eq_ignore_ascii_case("monsters") {
        let count: i32 = value
            .parse()
            .map_err(|_| format!("invalid monsters count: {value:?}"))?;
        if count < 0 {
            return Err(format!("invalid monsters count: {value:?}"));
        }
        meta.monster_count = count;
        meta.monster_count_set = true;
        return Ok(());
    }
    if key.eq_ignore_ascii_case("speedmodifier") {
        let modf: f64 = value
            .parse()
            .map_err(|_| format!("invalid speedModifier: {value:?}"))?;
        if !(0.5..=2.0).contains(&modf) {
            return Err(format!(
                "invalid speedModifier: {value:?} (must be between 0.5 and 2.0)"
            ));
        }
        meta.speed_modifier = modf;
        return Ok(());
    }
    Ok(())
}

/// `dotToken` must be a relative path under `maps/` (e.g. `tokens/logo.bmp`).
fn normalize_dot_token_path(value: &str) -> Result<String, String> {
    let t = value.trim().replace('\\', "/");
    if t.is_empty() {
        return Err("dotToken path is empty".into());
    }
    if t.starts_with('/') || t.starts_with("maps/") {
        return Err(format!(
            "invalid dotToken {value:?} (use a path relative to maps/, e.g. tokens/logo.bmp — not absolute / not maps/...)"
        ));
    }
    if t.split('/').any(|p| p.is_empty() || p == "." || p == "..") {
        return Err(format!(
            "invalid dotToken {value:?} (no '..' / '.' / empty segments)"
        ));
    }
    let ext = Path::new(&t)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !matches!(ext.as_str(), "tok" | "bmp" | "png" | "ico" | "svg") {
        return Err(format!(
            "invalid dotToken {value:?} (extension must be .tok, .bmp, .png, .ico, or .svg)"
        ));
    }
    Ok(t)
}

fn parse_start_pair(value: &str) -> Result<StartPos, String> {
    let Some((xs, ys)) = value.split_once(',') else {
        return Err("expected x,y".into());
    };
    let x: i32 = xs
        .trim()
        .parse()
        .map_err(|_| format!("invalid playerStart: {value:?}"))?;
    let y: i32 = ys
        .trim()
        .parse()
        .map_err(|_| format!("invalid playerStart: {value:?}"))?;
    Ok(StartPos { x, y })
}

fn parse_start_list(value: &str) -> Result<Vec<StartPos>, String> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for part in value.split(';') {
        let part = part.trim();
        if !part.is_empty() {
            out.push(parse_start_pair(part)?);
        }
    }
    Ok(out)
}
