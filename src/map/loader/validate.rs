//! Playability checks: dots reachable, spawns valid, safe monster distance.

use std::collections::HashSet;

use super::super::types::{Cell, GameMap, MIN_MONSTER_SPAWN_DISTANCE};
use super::bfs::{bfs_distances, bfs_reachable, walkable_degree};

pub fn validate_map(m: &GameMap) -> Result<(), String> {
    let (start_x, start_y) = resolve_player_start(m)?;
    validate_monster_starts(m, start_x, start_y)?;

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

fn resolve_player_start(m: &GameMap) -> Result<(i32, i32), String> {
    if let Some(p) = m.player_start {
        if p.x < 0 || p.y < 0 || p.x >= m.width as i32 || p.y >= m.height as i32 {
            return Err(format!("playerStart is out of bounds ({},{})", p.x, p.y));
        }
        if m.is_wall(p.x, p.y) {
            return Err(format!("playerStart is on a wall ({},{})", p.x, p.y));
        }
        return Ok((p.x, p.y));
    }

    for y in 0..m.height {
        for x in 0..m.width {
            if m.cells[y * m.width + x] != Cell::Wall {
                return Ok((x as i32, y as i32));
            }
        }
    }
    Err("map has no walkable cells".into())
}

/// A monster start must not sit on the player start — including the implicit one
/// that [`resolve_player_start`] picks when the map has no `P`.
fn validate_monster_starts(m: &GameMap, start_x: i32, start_y: i32) -> Result<(), String> {
    let mut used = HashSet::new();
    used.insert((start_x, start_y));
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
    Ok(())
}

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
        if d < MIN_MONSTER_SPAWN_DISTANCE {
            return Err(format!(
                "map '{}': monster at ({},{}) is too close to player start (dist {d}, need >= {MIN_MONSTER_SPAWN_DISTANCE})",
                m.name, mx, my
            ));
        }
    }
    if nearest == i32::MAX {
        return Ok(());
    }

    let mut safe_junction = false;
    'search: for y in 0..m.height {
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
                break 'search;
            }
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
