#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    Up = 0,
    Down = 1,
    Left = 2,
    Right = 3,
}

macro_rules! all_cardinals {
    () => {
        [
            Direction::Up,
            Direction::Down,
            Direction::Left,
            Direction::Right,
        ]
    };
}

/// `(dx, dy)` for grid steps — same as Go `directionDelta`.
#[inline]
pub const fn direction_delta(d: Direction) -> (i32, i32) {
    match d {
        Direction::Up => (0, -1),
        Direction::Down => (0, 1),
        Direction::Left => (-1, 0),
        Direction::Right => (1, 0),
    }
}

/// Same order as Go `[]Direction{Up, Down, Left, Right}` in `chooseDirection` fallback.
pub const ALL_CARDINALS: [Direction; 4] = all_cardinals!();
