//! Ghost-style chaser (`internal/actors/monster.go`).

use crate::{
    map::GameMap,
    movement::{direction_delta, Direction, ALL_CARDINALS},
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

    /// `self_idx` matches Go's `self` pointer into the `monsters` slice.
    pub fn move_on_map(
        &mut self,
        self_idx: usize,
        m: &GameMap,
        player_x: i32,
        player_y: i32,
        monsters: &[Monster],
    ) {
        let (dx, dy) = direction_delta(self.direction);
        let mut new_x = self.x + dx;
        let mut new_y = self.y + dy;

        let wall_ahead = m.is_wall(new_x, new_y);
        let monster_ahead = is_occupied_by_monster(new_x, new_y, monsters, self_idx);

        if wall_ahead || monster_ahead {
            self.direction = self.choose_direction(self_idx, m, player_x, player_y, monsters);
            let (dx, dy) = direction_delta(self.direction);
            new_x = self.x + dx;
            new_y = self.y + dy;
        }

        if !m.is_wall(new_x, new_y) && !is_occupied_by_monster(new_x, new_y, monsters, self_idx) {
            self.x = new_x;
            self.y = new_y;
        }
    }

    fn choose_direction(
        &self,
        self_idx: usize,
        m: &GameMap,
        player_x: i32,
        player_y: i32,
        monsters: &[Monster],
    ) -> Direction {
        let dx = player_x - self.x;
        let dy = player_y - self.y;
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
            let (ndx, ndy) = direction_delta(*d);
            let nx = self.x + ndx;
            let ny = self.y + ndy;
            if !m.is_wall(nx, ny) && !is_occupied_by_monster(nx, ny, monsters, self_idx) {
                return *d;
            }
        }

        for d in ALL_CARDINALS {
            let (ndx, ndy) = direction_delta(d);
            let nx = self.x + ndx;
            let ny = self.y + ndy;
            if !m.is_wall(nx, ny) && !is_occupied_by_monster(nx, ny, monsters, self_idx) {
                return d;
            }
        }

        self.direction
    }
}

fn is_occupied_by_monster(x: i32, y: i32, monsters: &[Monster], self_idx: usize) -> bool {
    for (i, m) in monsters.iter().enumerate() {
        if i == self_idx {
            continue;
        }
        if m.x == x && m.y == y {
            return true;
        }
    }
    false
}
