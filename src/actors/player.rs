//! Pac-style player: queued turns and grid steps (`internal/actors/player.go`).

use crate::{
    map::GameMap,
    movement::{Direction, direction_delta},
};

#[derive(Clone, Debug)]
pub struct Player {
    pub x: i32,
    pub y: i32,
    pub direction: Direction,
    pub desired: Direction,
    /// At most one pending turn after [`desired`](Self::desired).
    pub queued: Option<Direction>,
}

impl Player {
    pub fn new(x: i32, y: i32) -> Self {
        Self {
            x,
            y,
            direction: Direction::Right,
            desired: Direction::Right,
            queued: None,
        }
    }

    /// Remember at most **one** queued direction after [`desired`](Self::desired) (two intents total).
    /// A new key replaces any older queued plan.
    pub fn set_direction(&mut self, d: Direction) {
        if d == self.desired {
            return;
        }
        self.desired = d;
        if self.queued != Some(d) {
            self.queued = Some(d);
        }
    }

    pub fn move_on_map(&mut self, m: &GameMap) {
        if self.desired != self.direction {
            let (dx, dy) = direction_delta(self.desired);
            if !m.is_wall(self.x + dx, self.y + dy) {
                self.direction = self.desired;
                self.drop_queued(self.direction);
            } else {
                self.apply_queued_turn(m);
            }
        } else {
            self.apply_queued_turn(m);
        }

        let (dx, dy) = direction_delta(self.direction);
        let new_x = self.x + dx;
        let new_y = self.y + dy;
        if !m.is_wall(new_x, new_y) {
            self.x = new_x;
            self.y = new_y;
        }
    }

    fn apply_queued_turn(&mut self, m: &GameMap) {
        let Some(d) = self.queued else {
            return;
        };
        let (dx, dy) = direction_delta(d);
        if !m.is_wall(self.x + dx, self.y + dy) {
            self.desired = d;
            self.direction = d;
            self.queued = None;
        }
    }

    fn drop_queued(&mut self, d: Direction) {
        if self.queued == Some(d) {
            self.queued = None;
        }
    }
}
