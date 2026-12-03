//! Multi-source BFS over walkable grid cells.

use super::super::types::WalkableGrid;

/// BFS distances from any of `starts`; `-1` = unreachable / wall.
pub fn bfs_distances(m: &impl WalkableGrid, starts: &[(i32, i32)]) -> Vec<i32> {
    let mut dist = vec![-1i32; m.width() * m.height()];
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
        let d0 = dist[y as usize * m.width() + x as usize];
        for (dx, dy) in neighbors {
            let nx = x + dx;
            let ny = y + dy;
            if let Some(i) = m.idx(nx, ny)
                && !m.is_wall(nx, ny)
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

pub fn bfs_reachable(m: &impl WalkableGrid, start_x: i32, start_y: i32) -> Vec<bool> {
    bfs_distances(m, &[(start_x, start_y)])
        .into_iter()
        .map(|d| d >= 0)
        .collect()
}

pub fn walkable_degree(m: &impl WalkableGrid, x: i32, y: i32) -> u32 {
    let mut n = 0u32;
    for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
        if !m.is_wall(x + dx, y + dy) {
            n += 1;
        }
    }
    n
}
