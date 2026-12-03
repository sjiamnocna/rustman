//! Pac-style player: latest steer intent + grid steps (`internal/actors/player.go`).

use crate::{
    map::GameMap,
    movement::{Direction, direction_delta},
};

#[derive(Clone, Debug)]
pub struct Player {
    pub x: i32,
    pub y: i32,
    pub direction: Direction,
    /// Latest steer command; applied on the next cell where that turn is open.
    pub desired: Direction,
}

impl Player {
    pub fn new(x: i32, y: i32) -> Self {
        Self {
            x,
            y,
            direction: Direction::Right,
            desired: Direction::Right,
        }
    }

    /// Collapse every direction change to this one intent (last key wins).
    pub fn set_direction(&mut self, d: Direction) {
        self.desired = d;
    }

    pub fn move_on_map(&mut self, m: &GameMap) {
        let (dx, dy) = direction_delta(self.desired);
        if !m.is_wall(self.x + dx, self.y + dy) {
            self.direction = self.desired;
        }

        let (dx, dy) = direction_delta(self.direction);
        let new_x = self.x + dx;
        let new_y = self.y + dy;
        if !m.is_wall(new_x, new_y) {
            self.x = new_x;
            self.y = new_y;
        }
    }
}
