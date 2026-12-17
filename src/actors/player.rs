//! Pac-style player: queued steer intent + grid steps (`internal/actors/player.go`).

use std::collections::VecDeque;

use crate::{
    map::GameMap,
    movement::{Direction, direction_delta},
};

/// How many taps may be buffered while waiting for a corridor to open.
const TURN_QUEUE_CAP: usize = 2;

#[derive(Clone, Debug)]
pub struct Player {
    pub x: i32,
    pub y: i32,
    pub direction: Direction,
    /// Head of the turn queue; retried every tick until that neighbor is open.
    pub desired: Direction,
    /// Buffered taps in press order (max [`TURN_QUEUE_CAP`]); `desired` mirrors the head.
    turn_queue: VecDeque<Direction>,
}

impl Player {
    pub fn new(x: i32, y: i32) -> Self {
        Self {
            x,
            y,
            direction: Direction::Right,
            desired: Direction::Right,
            turn_queue: VecDeque::new(),
        }
    }

    /// Queue a turn intent. Quick successive taps are buffered in press order
    /// (last [`TURN_QUEUE_CAP`] win) instead of overwriting a pending turn, so
    /// fast arrow mashing is not lost. Survives across frames until applied.
    pub fn set_direction(&mut self, d: Direction) {
        if self.desired == d || self.turn_queue.back() == Some(&d) {
            return;
        }
        self.turn_queue.push_back(d);
        while self.turn_queue.len() > TURN_QUEUE_CAP {
            self.turn_queue.pop_front();
        }
        self.desired = self.turn_queue[0];
    }

    pub fn move_on_map(&mut self, m: &GameMap) {
        // Apply the first buffered turn whose target cell is open; turns before
        // it were blocked at this tile and are dropped. If none is open, keep
        // the current direction and retry the queue on the next tick.
        if let Some(pos) = self.turn_queue.iter().position(|&d| {
            let (dx, dy) = direction_delta(d);
            !m.is_wall(self.x + dx, self.y + dy)
        }) {
            self.direction = self.turn_queue[pos];
            self.turn_queue.drain(..=pos);
        }
        self.desired = self.turn_queue.front().copied().unwrap_or(self.direction);

        let (dx, dy) = direction_delta(self.direction);
        let new_x = self.x + dx;
        let new_y = self.y + dy;
        if !m.is_wall(new_x, new_y) {
            self.x = new_x;
            self.y = new_y;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::Cell;

    fn map_with_walls(width: usize, height: usize, walls: &[(i32, i32)]) -> GameMap {
        let mut m = GameMap {
            width,
            height,
            cells: vec![Cell::Empty; width * height],
            dots_remaining: 0,
            name: "test".into(),
            material: String::new(),
            dot_token: String::new(),
            monster_count: 0,
            speed_modifier: 1.0,
            player_start: None,
            monster_starts: Vec::new(),
        };
        for &(x, y) in walls {
            m.cells[y as usize * width + x as usize] = Cell::Wall;
        }
        m
    }

    #[test]
    fn quick_double_tap_is_buffered_and_applied_in_order() {
        let m = map_with_walls(3, 3, &[]);
        let mut p = Player::new(1, 1); // moving Right
        p.set_direction(Direction::Up);
        p.set_direction(Direction::Left);
        p.move_on_map(&m); // Up applies first
        assert_eq!((p.x, p.y, p.direction), (1, 0, Direction::Up));
        p.move_on_map(&m); // then the buffered Left
        assert_eq!((p.x, p.y, p.direction), (0, 0, Direction::Left));
    }

    #[test]
    fn blocked_head_does_not_swallow_a_later_open_turn() {
        // Up is walled at (1,0); tapping Up then Left must still go Left now.
        let m = map_with_walls(3, 3, &[(1, 0)]);
        let mut p = Player::new(1, 1);
        p.set_direction(Direction::Up);
        p.set_direction(Direction::Left);
        p.move_on_map(&m);
        assert_eq!(p.direction, Direction::Left);
        assert_eq!((p.x, p.y), (0, 1));
    }

    #[test]
    fn pending_turn_is_retried_until_corridor_opens() {
        // Wall above (1,1) but open above (2,1): going Right, tap Up —
        // first tick keeps Right, next tick turns Up.
        let m = map_with_walls(3, 3, &[(1, 0)]);
        let mut p = Player::new(1, 1);
        p.set_direction(Direction::Up);
        p.move_on_map(&m);
        assert_eq!(p.direction, Direction::Right);
        assert_eq!((p.x, p.y), (2, 1));
        p.move_on_map(&m);
        assert_eq!(p.direction, Direction::Up);
        assert_eq!((p.x, p.y), (2, 0));
    }

    #[test]
    fn queue_is_capped_and_deduped() {
        let m = map_with_walls(5, 5, &[]);
        let mut p = Player::new(2, 2);
        p.set_direction(Direction::Up);
        p.set_direction(Direction::Up); // duplicate ignored
        p.set_direction(Direction::Left);
        p.set_direction(Direction::Down); // pushes Up out (cap 2)
        assert_eq!(p.desired, Direction::Left);
        p.move_on_map(&m);
        assert_eq!(p.direction, Direction::Left);
        p.move_on_map(&m);
        assert_eq!(p.direction, Direction::Down);
    }
}
