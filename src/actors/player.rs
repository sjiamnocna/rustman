//! Pac-style player: queued turns and grid steps (`internal/actors/player.go`).

use crate::{
    map::GameMap,
    movement::{direction_delta, Direction},
};

#[derive(Clone, Debug)]
pub struct Player {
    pub x: i32,
    pub y: i32,
    pub direction: Direction,
    pub desired: Direction,
    pub queue: Vec<Direction>,
}

impl Player {
    pub fn new(x: i32, y: i32) -> Self {
        Self {
            x,
            y,
            direction: Direction::Right,
            desired: Direction::Right,
            queue: Vec::new(),
        }
    }

    /// Remember at most **one** queued direction after [`desired`](Self::desired) (two intents total).
    /// A new key replaces any older queued plan (same as trimming the tail to length 1 before recording).
    pub fn set_direction(&mut self, d: Direction) {
        if d == self.desired {
            return;
        }
        self.desired = d;
        if self.queue.last() != Some(&d) {
            self.queue.push(d);
            if self.queue.len() > 1 {
                self.queue.drain(0..self.queue.len() - 1);
            }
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
        let mut i = 0usize;
        while i < self.queue.len() {
            let d = self.queue[i];
            let (dx, dy) = direction_delta(d);
            if !m.is_wall(self.x + dx, self.y + dy) {
                self.desired = d;
                self.direction = d;
                self.queue.drain(0..=i);
                return;
            }
            i += 1;
        }
    }

    fn drop_queued(&mut self, d: Direction) {
        if self.queue.is_empty() {
            return;
        }
        self.queue.retain(|&q| q != d);
    }
}
