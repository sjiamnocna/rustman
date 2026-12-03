//! Ghost-style chaser (`internal/actors/monster.go`).
//! Monsters never share a cell; a peer ahead is treated like a wall (re-chase).

use crate::{
    map::GameMap,
    movement::{ALL_CARDINALS, Direction, direction_delta},
};

#[derive(Clone, Debug)]
pub struct Monster {
    pub x: i32,
    pub y: i32,
    pub direction: Direction,
}

impl Monster {
    pub fn new(x: i32, y: i32, dir: Direction) -> Self {
        Self {
            x,
            y,
            direction: dir,
        }
    }

    /// Step one monster using **live** peer positions (earlier movers already updated).
    pub fn move_among(
        monsters: &mut [Monster],
        self_idx: usize,
        m: &GameMap,
        player_x: i32,
        player_y: i32,
    ) {
        let (x, y, dir) = {
            let s = &monsters[self_idx];
            (s.x, s.y, s.direction)
        };
        let (dx, dy) = direction_delta(dir);
        let ahead_x = x + dx;
        let ahead_y = y + dy;

        let blocked = m.is_wall(ahead_x, ahead_y)
            || is_occupied_by_monster(ahead_x, ahead_y, monsters, self_idx);

        let new_dir = if blocked {
            // Same choice as hitting a wall: pick a free step toward the player.
            choose_chase_direction(x, y, self_idx, m, player_x, player_y, monsters)
        } else {
            dir
        };

        let (ndx, ndy) = direction_delta(new_dir);
        let nx = x + ndx;
        let ny = y + ndy;
        monsters[self_idx].direction = new_dir;
        if !m.is_wall(nx, ny) && !is_occupied_by_monster(nx, ny, monsters, self_idx) {
            monsters[self_idx].x = nx;
            monsters[self_idx].y = ny;
        }
    }
}

fn choose_chase_direction(
    x: i32,
    y: i32,
    self_idx: usize,
    m: &GameMap,
    player_x: i32,
    player_y: i32,
    monsters: &[Monster],
) -> Direction {
    let dx = player_x - x;
    let dy = player_y - y;
    let abs_dx = dx.abs();
    let abs_dy = dy.abs();

    let mut candidates: Vec<Direction> = Vec::with_capacity(4);
    if abs_dx >= abs_dy {
        if dx > 0 {
            candidates.push(Direction::Right);
        } else if dx < 0 {
            candidates.push(Direction::Left);
        }
        if dy > 0 {
            candidates.push(Direction::Down);
        } else if dy < 0 {
            candidates.push(Direction::Up);
        }
    } else {
        if dy > 0 {
            candidates.push(Direction::Down);
        } else if dy < 0 {
            candidates.push(Direction::Up);
        }
        if dx > 0 {
            candidates.push(Direction::Right);
        } else if dx < 0 {
            candidates.push(Direction::Left);
        }
    }

    for d in &candidates {
        if can_step(x, y, *d, self_idx, m, monsters) {
            return *d;
        }
    }
    for d in ALL_CARDINALS {
        if can_step(x, y, d, self_idx, m, monsters) {
            return d;
        }
    }
    monsters[self_idx].direction
}

fn can_step(
    x: i32,
    y: i32,
    d: Direction,
    self_idx: usize,
    m: &GameMap,
    monsters: &[Monster],
) -> bool {
    let (dx, dy) = direction_delta(d);
    let nx = x + dx;
    let ny = y + dy;
    !m.is_wall(nx, ny) && !is_occupied_by_monster(nx, ny, monsters, self_idx)
}

fn is_occupied_by_monster(x: i32, y: i32, monsters: &[Monster], self_idx: usize) -> bool {
    monsters
        .iter()
        .enumerate()
        .any(|(i, m)| i != self_idx && m.x == x && m.y == y)
}
