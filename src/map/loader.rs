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

        if trimmed.contains(':') || trimmed.contains('=') {
            if let Some((key, value)) = parse_map_meta_line(trimmed) {
                match key.to_lowercase().as_str() {
                    "name" => {
                        name = value.to_string();
                        continue;
                    }
                    "material" => {
                        material = value.to_string();
                        continue;
                    }
                    "playerstart" => {
                        player_start = Some(parse_start_pair(value)?);
                        continue;
                    }
                    "monsterstart" | "monsterstarts" => {
                        monster_starts.extend(parse_start_list(value)?);
                        continue;
                    }
                    "monsters" => {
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
                    "speedmodifier" => {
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
                    _ => {}
                }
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
    let width = grid_lines
        .iter()
        .map(|l| l.chars().count())
        .max()
        .unwrap_or(0);

    let mut cells = vec![Cell::Empty; width * height];

    for (y, line) in grid_lines.iter().enumerate() {
        for (x, ch) in line.chars().enumerate() {
            let i = y * width + x;
            match ch {
                'O' | 'o' | '0' => cells[i] = Cell::Wall,
                '-' => cells[i] = Cell::Dot,
                'P' => {
                    if grid_player_start.is_some() {
                        return Err("multiple player starts found".into());
                    }
                    grid_player_start = Some(StartPos {
                        x: x as i32,
                        y: y as i32,
                    });
                    cells[i] = Cell::Empty;
                }
                'M' => {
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
        name,
        material,
        monster_count,
        speed_modifier,
        player_start,
        monster_starts,
    })
}

fn parse_start_pair(value: &str) -> Result<StartPos, String> {
    let parts: Vec<&str> = value.split(',').collect();
    if parts.len() != 2 {
        return Err("expected x,y".into());
    }
    let x: i32 = parts[0]
        .trim()
        .parse()
        .map_err(|_| format!("invalid playerStart: {value:?}"))?;
    let y: i32 = parts[1]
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

    Ok(())
}

fn bfs_reachable(m: &GameMap, start_x: i32, start_y: i32) -> Vec<bool> {
    let mut seen = vec![false; m.width * m.height];
    if start_x < 0 || start_y < 0 {
        return seen;
    }
    let sx = start_x as usize;
    let sy = start_y as usize;
    if sx >= m.width || sy >= m.height {
        return seen;
    }
    if m.is_wall(start_x, start_y) {
        return seen;
    }

    let mut qx = vec![start_x];
    let mut qy = vec![start_y];
    seen[sy * m.width + sx] = true;

    let neighbors = [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)];
    let mut qi = 0usize;
    while qi < qx.len() {
        let x = qx[qi];
        let y = qy[qi];
        qi += 1;
        for (dx, dy) in neighbors {
            let nx = x + dx;
            let ny = y + dy;
            if let Some(i) = m.idx(nx, ny) {
                if m.cells[i] != Cell::Wall && !seen[i] {
                    seen[i] = true;
                    qx.push(nx);
                    qy.push(ny);
                }
            }
        }
    }
    seen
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
}
