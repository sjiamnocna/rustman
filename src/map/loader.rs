//! Text map files: parse, validate, load (`internal/maps/map.go`).

use std::{
    fs,
    io::{BufRead, BufReader},
    path::Path,
};

use super::types::{Cell, GameMap, StartPos};

#[derive(Debug, thiserror::Error)]
pub enum MapLoadError {
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Parse(String),
}

/// Parse a full map pack from an in-memory string (baked binary pack or file contents).
///
/// **Every** level is parsed and playability-validated (dots, spawns, safe exit, …)
/// before the pack is accepted — same path `build.rs` uses before baking.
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

fn parse_map_meta_line(line: &str) -> Option<(&str, &str)> {
    let trimmed = line.trim();
    if let Some(idx) = trimmed.find(':') {
        let key = trimmed[..idx].trim();
        let value = trimmed[idx + 1..].trim();
        return Some((key, value));
    }
    if let Some(idx) = trimmed.find('=') {
        let key = trimmed[..idx].trim();
        let value = trimmed[idx + 1..].trim();
        return Some((key, value));
    }
    None
}

fn parse_map(lines: &[String]) -> Result<GameMap, String> {
    if lines.is_empty() {
        return Err("empty map".into());
    }

    let mut name = String::new();
    let mut material = String::new();
    let mut dot_token = String::new();
    let mut monster_count = 1i32;
    let mut monster_count_set = false;
    let mut speed_modifier = 1.0f64;
    let mut player_start: Option<StartPos> = None;
    let mut monster_starts: Vec<StartPos> = Vec::new();
    let mut grid_player_start: Option<StartPos> = None;
    let mut grid_monster_starts: Vec<StartPos> = Vec::new();
    let mut grid_lines: Vec<String> = Vec::new();

    for line in lines {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        if (trimmed.contains(':') || trimmed.contains('='))
            && let Some((key, value)) = parse_map_meta_line(trimmed)
        {
            if key.eq_ignore_ascii_case("name") {
                name = value.to_string();
                continue;
            }
            if key.eq_ignore_ascii_case("material") {
                material = value.to_string();
                continue;
            }
            if key.eq_ignore_ascii_case("dottoken") || key.eq_ignore_ascii_case("dot_token") {
                dot_token = normalize_dot_token_path(value)?;
                continue;
            }
            if key.eq_ignore_ascii_case("playerstart") {
                player_start = Some(parse_start_pair(value)?);
                continue;
            }
            if key.eq_ignore_ascii_case("monsterstart") || key.eq_ignore_ascii_case("monsterstarts")
            {
                monster_starts.extend(parse_start_list(value)?);
                continue;
            }
            if key.eq_ignore_ascii_case("monsters") {
                let count: i32 = value
                    .parse()
                    .map_err(|_| format!("invalid monsters count: {value:?}"))?;
                if count < 0 {
                    return Err(format!("invalid monsters count: {value:?}"));
                }
                monster_count = count;
                monster_count_set = true;
                continue;
            }
            if key.eq_ignore_ascii_case("speedmodifier") {
                let modf: f64 = value
                    .parse()
                    .map_err(|_| format!("invalid speedModifier: {value:?}"))?;
                if modf < 0.5 || modf > 2.0 {
                    return Err(format!(
                        "invalid speedModifier: {value:?} (must be between 0.5 and 2.0)"
                    ));
                }
                speed_modifier = modf;
                continue;
            }
        }

        grid_lines.push(trimmed.to_string());
    }

    if grid_lines.is_empty() {
        return Err("map has no grid data".into());
    }
    if !monster_count_set {
        monster_count = 1;
    }

    let height = grid_lines.len();
    // Map grids are ASCII; byte length matches cell count.
    let width = grid_lines.iter().map(|l| l.len()).max().unwrap_or(0);

    let mut cells = vec![Cell::Empty; width * height];
    let mut dots_remaining = 0usize;

    for (y, line) in grid_lines.iter().enumerate() {
        for (x, ch) in line.bytes().enumerate() {
            let i = y * width + x;
            match ch {
                b'O' | b'o' | b'0' => cells[i] = Cell::Wall,
                b'-' => {
                    cells[i] = Cell::Dot;
                    dots_remaining += 1;
                }
                b'P' => {
                    if grid_player_start.is_some() {
                        return Err("multiple player starts found".into());
                    }
                    grid_player_start = Some(StartPos {
                        x: x as i32,
                        y: y as i32,
                    });
                    cells[i] = Cell::Empty;
                }
                b'M' => {
                    grid_monster_starts.push(StartPos {
                        x: x as i32,
                        y: y as i32,
                    });
                    cells[i] = Cell::Empty;
                }
                _ => cells[i] = Cell::Empty,
            }
        }
    }

    if let Some(p) = grid_player_start {
        player_start = Some(p);
    }
    if !grid_monster_starts.is_empty() {
        monster_starts.clone_from(&grid_monster_starts);
        monster_count = grid_monster_starts.len() as i32;
    }

    Ok(GameMap {
        width,
        height,
        cells,
        dots_remaining,
        name,
        material,
        dot_token,
        monster_count,
        speed_modifier,
        player_start,
        monster_starts,
    })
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
    if !matches!(ext.as_str(), "tok" | "bmp" | "png" | "ico") {
        return Err(format!(
            "invalid dotToken {value:?} (extension must be .tok, .bmp, .png, or .ico)"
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
        if part.is_empty() {
            continue;
        }
        out.push(parse_start_pair(part)?);
    }
    Ok(out)
}

fn validate_map(m: &GameMap) -> Result<(), String> {
    let (mut start_x, mut start_y) = (-1i32, -1i32);
    if let Some(p) = m.player_start {
        if p.x < 0 || p.y < 0 || p.x >= m.width as i32 || p.y >= m.height as i32 {
            return Err(format!("playerStart is out of bounds ({},{})", p.x, p.y));
        }
        if m.is_wall(p.x, p.y) {
            return Err(format!("playerStart is on a wall ({},{})", p.x, p.y));
        }
        start_x = p.x;
        start_y = p.y;
    } else {
        'outer: for y in 0..m.height {
            for x in 0..m.width {
                if m.cells[y * m.width + x] != Cell::Wall {
                    start_x = x as i32;
                    start_y = y as i32;
                    break 'outer;
                }
            }
        }
        if start_x < 0 {
            return Err("map has no walkable cells".into());
        }
    }

    let mut used = std::collections::HashSet::new();
    if let Some(p) = m.player_start {
        used.insert((p.x, p.y));
    }
    for pos in &m.monster_starts {
        if pos.x < 0 || pos.y < 0 || pos.x >= m.width as i32 || pos.y >= m.height as i32 {
            return Err(format!(
                "monsterStart is out of bounds ({},{})",
                pos.x, pos.y
            ));
        }
        if m.is_wall(pos.x, pos.y) {
            return Err(format!("monsterStart is on a wall ({},{})", pos.x, pos.y));
        }
        if !used.insert((pos.x, pos.y)) {
            return Err(format!("duplicate start position ({},{})", pos.x, pos.y));
        }
    }

    let mut dot_count = 0usize;
    let (mut dot_start_x, mut dot_start_y) = (-1i32, -1i32);
    for y in 0..m.height {
        for x in 0..m.width {
            if m.cells[y * m.width + x] == Cell::Dot {
                dot_count += 1;
                if dot_start_x < 0 {
                    dot_start_x = x as i32;
                    dot_start_y = y as i32;
                }
            }
        }
    }

    if dot_count == 0 {
        return Ok(());
    }

    let reachable = bfs_reachable(m, start_x, start_y);
    for y in 0..m.height {
        for x in 0..m.width {
            if m.cells[y * m.width + x] == Cell::Dot && !reachable[y * m.width + x] {
                return Err(format!(
                    "map '{}': unreachable dot at row {}, col {}",
                    m.name, y, x
                ));
            }
        }
    }

    let dot_reachable = bfs_reachable(m, dot_start_x, dot_start_y);
    for y in 0..m.height {
        for x in 0..m.width {
            if m.cells[y * m.width + x] == Cell::Dot && !dot_reachable[y * m.width + x] {
                return Err(format!(
                    "map '{}': separated dots; dot at row {}, col {} is disconnected",
                    m.name, y, x
                ));
            }
        }
    }

    validate_player_can_avoid_monsters(m, start_x, start_y)?;

    Ok(())
}

/// Player must have room to leave the spawn corridor before a monster can force a meeting:
/// at least one walkable junction (3+ exits) that the player can reach in strictly fewer
/// steps than any monster, and spawn at least [`MIN_MONSTER_SPAWN_DIST`] away.
const MIN_MONSTER_SPAWN_DIST: i32 = 3;

fn validate_player_can_avoid_monsters(
    m: &GameMap,
    start_x: i32,
    start_y: i32,
) -> Result<(), String> {
    if m.monster_starts.is_empty() {
        return Ok(());
    }

    let dist_p = bfs_distances(m, &[(start_x, start_y)]);
    let monster_cells: Vec<(i32, i32)> = m.monster_starts.iter().map(|s| (s.x, s.y)).collect();
    let dist_m = bfs_distances(m, &monster_cells);

    let mut nearest = i32::MAX;
    for (mx, my) in &monster_cells {
        let i = *my as usize * m.width + *mx as usize;
        let d = dist_p[i];
        if d < 0 {
            continue;
        }
        nearest = nearest.min(d);
        if d < MIN_MONSTER_SPAWN_DIST {
            return Err(format!(
                "map '{}': monster at ({},{}) is too close to player start (dist {d}, need >= {MIN_MONSTER_SPAWN_DIST})",
                m.name, mx, my
            ));
        }
    }
    if nearest == i32::MAX {
        return Ok(());
    }

    let mut safe_junction = false;
    for y in 0..m.height {
        for x in 0..m.width {
            let i = y * m.width + x;
            if m.cells[i] == Cell::Wall {
                continue;
            }
            let dp = dist_p[i];
            let dm = dist_m[i];
            if dp < 0 || dm < 0 || dp >= dm {
                continue;
            }
            if walkable_degree(m, x as i32, y as i32) >= 3 {
                safe_junction = true;
                break;
            }
        }
        if safe_junction {
            break;
        }
    }

    if !safe_junction {
        return Err(format!(
            "map '{}': player has no safe exit before meeting a monster \
             (need a junction the player can reach strictly sooner than any monster)",
            m.name
        ));
    }

    Ok(())
}

fn walkable_degree(m: &GameMap, x: i32, y: i32) -> u32 {
    let mut n = 0u32;
    for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
        if !m.is_wall(x + dx, y + dy) {
            n += 1;
        }
    }
    n
}

fn bfs_reachable(m: &GameMap, start_x: i32, start_y: i32) -> Vec<bool> {
    bfs_distances(m, &[(start_x, start_y)])
        .into_iter()
        .map(|d| d >= 0)
        .collect()
}

/// BFS distances from any of `starts`; `-1` = unreachable / wall.
fn bfs_distances(m: &GameMap, starts: &[(i32, i32)]) -> Vec<i32> {
    let mut dist = vec![-1i32; m.width * m.height];
    let mut qx = Vec::new();
    let mut qy = Vec::new();
    for &(sx, sy) in starts {
        if m.is_wall(sx, sy) {
            continue;
        }
        if let Some(i) = m.idx(sx, sy)
            && dist[i] < 0
        {
            dist[i] = 0;
            qx.push(sx);
            qy.push(sy);
        }
    }

    let neighbors = [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)];
    let mut qi = 0usize;
    while qi < qx.len() {
        let x = qx[qi];
        let y = qy[qi];
        qi += 1;
        let d0 = dist[y as usize * m.width + x as usize];
        for (dx, dy) in neighbors {
            let nx = x + dx;
            let ny = y + dy;
            if let Some(i) = m.idx(nx, ny)
                && m.cells[i] != Cell::Wall
                && dist[i] < 0
            {
                dist[i] = d0 + 1;
                qx.push(nx);
                qy.push(ny);
            }
        }
    }
    dist
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fmt::Write as _;

    #[test]
    fn load_two_maps_same_size() {
        let mut s = String::new();
        writeln!(s, "OOOOOO").unwrap();
        writeln!(s, "O----O").unwrap();
        writeln!(s, "O----O").unwrap();
        writeln!(s, "OOOOOO").unwrap();
        writeln!(s, "---").unwrap();
        writeln!(s, "OOOOOO").unwrap();
        writeln!(s, "O----O").unwrap();
        writeln!(s, "O----O").unwrap();
        writeln!(s, "OOOOOO").unwrap();
        let path = std::env::temp_dir().join(format!("rustman_maps_{}.txt", std::process::id()));
        std::fs::write(&path, s).unwrap();
        let maps = load_maps_from_file(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(maps.len(), 2);
        assert_eq!(maps[0].width, 6);
        assert_eq!(maps[0].height, 4);
    }

    #[test]
    fn load_baked_maps_pack() {
        let maps = crate::map::load_baked_maps().expect("load baked maps pack");
        assert_eq!(maps.len(), 5);
        assert_eq!(maps[0].name, "JANČA 2026");
        let (w, h) = (maps[0].width, maps[0].height);
        for m in &maps {
            assert_eq!((m.width, m.height), (w, h));
            assert!(m.dots_remaining > 0, "{}", m.name);
            assert!(
                !m.monster_starts.is_empty() || m.monster_count == 0,
                "{}",
                m.name
            );
        }
    }

    #[test]
    fn rejects_corridor_without_safe_exit() {
        // Player and monster on opposite ends of a single hallway — no junction
        // the player can claim before the monster.
        let s = "\
name: trap
P----M
";
        let err = load_maps_from_str(s).unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("safe exit") || msg.contains("too close"),
            "unexpected error: {msg}"
        );
    }

    #[test]
    fn accepts_spawn_with_nearby_junction() {
        // Player can duck down at a T-junction before the distant monster arrives.
        let s = "\
name: ok
P---------
-|--------
-|--------
-|-------M
";
        let maps = load_maps_from_str(s).expect("should accept");
        assert_eq!(maps.len(), 1);
        assert_eq!(maps[0].monster_starts.len(), 1);
    }
}
