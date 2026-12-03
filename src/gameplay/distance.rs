//! Flat distance field from a start cell (`-1` = unreachable).

use crate::map::{GameMap, WalkableGrid};

/// Flat row-major distance field, same layout as [`GameMap::cells`].
pub fn build_distance_map(m: &GameMap, start_x: i32, start_y: i32) -> Vec<i32> {
    let w = m.width();
    let h = m.height();
    let mut dist = vec![-1; w * h];

    if start_x < 0 || start_y < 0 || start_x >= w as i32 || start_y >= h as i32 {
        return dist;
    }
    if m.is_wall(start_x, start_y) {
        return dist;
    }

    let mut qx = vec![start_x];
    let mut qy = vec![start_y];
    dist[start_y as usize * w + start_x as usize] = 0;
    let neighbors = [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)];
    let mut qi = 0usize;
    while qi < qx.len() {
        let x = qx[qi];
        let y = qy[qi];
        qi += 1;
        let d0 = dist[y as usize * w + x as usize];
        for (dx, dy) in neighbors {
            let nx = x + dx;
            let ny = y + dy;
            if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                continue;
            }
            let i = ny as usize * w + nx as usize;
            if m.is_wall(nx, ny) || dist[i] != -1 {
                continue;
            }
            dist[i] = d0 + 1;
            qx.push(nx);
            qy.push(ny);
        }
    }
    dist
}
