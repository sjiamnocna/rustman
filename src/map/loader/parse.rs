//! Single-level text parse: metadata + ASCII grid → [`GameMap`].

use super::super::types::{Cell, GameMap, StartPos};
use super::meta::{MapMeta, apply_meta, parse_map_meta_line};

pub fn parse_map(lines: &[String]) -> Result<GameMap, String> {
    if lines.is_empty() {
        return Err("empty map".into());
    }

    let mut meta = MapMeta::default();
    let mut grid_lines: Vec<String> = Vec::new();

    for line in lines {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        if (trimmed.contains(':') || trimmed.contains('='))
            && let Some((key, value)) = parse_map_meta_line(trimmed)
        {
            apply_meta(&mut meta, key, value)?;
            continue;
        }

        grid_lines.push(trimmed.to_string());
    }

    if grid_lines.is_empty() {
        return Err("map has no grid data".into());
    }
    if !meta.monster_count_set {
        meta.monster_count = 1;
    }

    let parsed = parse_grid(&grid_lines)?;
    if let Some(p) = parsed.player_start {
        meta.player_start = Some(p);
    }
    if !parsed.monster_starts.is_empty() {
        meta.monster_starts.clone_from(&parsed.monster_starts);
        meta.monster_count = parsed.monster_starts.len() as i32;
    }

    Ok(GameMap {
        width: parsed.width,
        height: parsed.height,
        cells: parsed.cells,
        dots_remaining: parsed.dots_remaining,
        name: meta.name,
        material: meta.material,
        dot_token: meta.dot_token,
        monster_count: meta.monster_count,
        speed_modifier: meta.speed_modifier,
        player_start: meta.player_start,
        monster_starts: meta.monster_starts,
    })
}

struct ParsedGrid {
    cells: Vec<Cell>,
    dots_remaining: usize,
    height: usize,
    width: usize,
    player_start: Option<StartPos>,
    monster_starts: Vec<StartPos>,
}

fn parse_grid(grid_lines: &[String]) -> Result<ParsedGrid, String> {
    let height = grid_lines.len();
    let width = grid_lines.iter().map(|l| l.len()).max().unwrap_or(0);
    let mut cells = vec![Cell::Empty; width * height];
    let mut dots_remaining = 0usize;
    let mut player_start = None;
    let mut monster_starts = Vec::new();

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
                    if player_start.is_some() {
                        return Err("multiple player starts found".into());
                    }
                    player_start = Some(StartPos {
                        x: x as i32,
                        y: y as i32,
                    });
                    cells[i] = Cell::Empty;
                }
                b'M' => {
                    monster_starts.push(StartPos {
                        x: x as i32,
                        y: y as i32,
                    });
                    cells[i] = Cell::Empty;
                }
                other => {
                    return Err(format!(
                        "unknown grid character {:?} at row {y}, col {x} \
                         (use O wall, - dot, P player, M monster)",
                        other as char
                    ));
                }
            }
        }
    }

    Ok(ParsedGrid {
        cells,
        dots_remaining,
        height,
        width,
        player_start,
        monster_starts,
    })
}
