//! Level grid model: cells, dimensions, spawn metadata.

/// Read-only walkability query over a rectangular grid (BFS / placement).
pub trait WalkableGrid {
    fn width(&self) -> usize;
    fn height(&self) -> usize;
    fn is_wall(&self, x: i32, y: i32) -> bool;

    fn idx(&self, x: i32, y: i32) -> Option<usize> {
        if x < 0 || y < 0 {
            return None;
        }
        let (x, y) = (x as usize, y as usize);
        if x >= self.width() || y >= self.height() {
            return None;
        }
        Some(y * self.width() + x)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    Empty = 0,
    Wall = 1,
    Dot = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StartPos {
    pub x: i32,
    pub y: i32,
}

/// Minimum BFS distance a monster start must keep from the player start.
///
/// Shared by the map validator (which refuses such a pack at build time) and by
/// runtime placement (which drops a random spawn closer than this), so a pack
/// that passes the build is also acceptable to the spawner.
pub const MIN_MONSTER_SPAWN_DISTANCE: i32 = 5;

#[derive(Clone, Debug)]
pub struct GameMap {
    pub width: usize,
    pub height: usize,
    pub cells: Vec<Cell>,
    /// Cached count of [`Cell::Dot`] cells; kept in sync by [`Self::eat_dot`].
    pub dots_remaining: usize,
    pub name: String,
    pub material: String,
    /// Relative path under `maps/` to a token file (e.g. `tokens/logo.bmp`); empty → `tokens/default.*` or plain pellet.
    pub dot_token: String,
    pub monster_count: i32,
    pub speed_modifier: f64,
    pub player_start: Option<StartPos>,
    pub monster_starts: Vec<StartPos>,
}

impl WalkableGrid for GameMap {
    #[inline]
    fn width(&self) -> usize {
        self.width
    }

    #[inline]
    fn height(&self) -> usize {
        self.height
    }

    #[inline]
    fn is_wall(&self, x: i32, y: i32) -> bool {
        self.idx(x, y)
            .map(|i| self.cells[i] == Cell::Wall)
            .unwrap_or(true)
    }

    #[inline]
    fn idx(&self, x: i32, y: i32) -> Option<usize> {
        if x < 0 || y < 0 {
            return None;
        }
        let x = x as usize;
        let y = y as usize;
        if x >= self.width || y >= self.height {
            return None;
        }
        Some(y * self.width + x)
    }
}

impl GameMap {
    #[inline]
    pub fn idx(&self, x: i32, y: i32) -> Option<usize> {
        WalkableGrid::idx(self, x, y)
    }

    #[inline]
    pub fn is_wall(&self, x: i32, y: i32) -> bool {
        WalkableGrid::is_wall(self, x, y)
    }

    pub fn has_dot(&self, x: i32, y: i32) -> bool {
        self.idx(x, y)
            .map(|i| self.cells[i] == Cell::Dot)
            .unwrap_or(false)
    }

    /// Clears a dot cell. Returns `true` if a dot was present and removed.
    pub fn eat_dot(&mut self, x: i32, y: i32) -> bool {
        if let Some(i) = self.idx(x, y)
            && self.cells[i] == Cell::Dot
        {
            self.cells[i] = Cell::Empty;
            self.dots_remaining = self.dots_remaining.saturating_sub(1);
            return true;
        }
        false
    }

    #[inline]
    pub fn count_dots(&self) -> usize {
        self.dots_remaining
    }
}
