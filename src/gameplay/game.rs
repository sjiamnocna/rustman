//! Session rules: levels, lives, scoring, tick update (`internal/gameplay/game.go`).

use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

use rand::Rng;

use crate::{
    actors::{Monster, Player},
    map::{GameMap, StartPos},
    movement::Direction,
};

const DEFAULT_MIN_MONSTER_DISTANCE: i32 = 5;

/// Flat row-major distance field (`-1` = unreachable), same layout as [`GameMap::cells`].
fn build_distance_map(m: &GameMap, start_x: i32, start_y: i32) -> Vec<i32> {
    let w = m.width;
    let h = m.height;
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

pub struct Game {
    pub maps: Vec<GameMap>,
    pub current_level: usize,
    pub current_map: GameMap,
    pub player: Player,
    pub monsters: Vec<Monster>,
    pub game_over: bool,
    pub won: bool,
    pub score: i32,
    pub lives: i32,
    pub life_lost: bool,
    pub disable_monsters: bool,
    pub dot_eaten: bool,
    pub current_speed_modifier: f64,
    pub level_completed: bool,
    pub bust_paused: bool,
    bust_pause_until: Option<Instant>,
    pending_respawn: bool,
}

impl Game {
    pub fn new(maps: Vec<GameMap>, disable_monsters: bool) -> Option<Self> {
        if maps.is_empty() {
            return None;
        }
        let mut g = Self {
            current_map: maps[0].clone(),
            maps,
            current_level: 0,
            player: Player::new(0, 0),
            monsters: Vec::new(),
            game_over: false,
            won: false,
            score: 0,
            lives: 4,
            life_lost: false,
            disable_monsters,
            dot_eaten: false,
            current_speed_modifier: 1.0,
            level_completed: false,
            bust_paused: false,
            bust_pause_until: None,
            pending_respawn: false,
        };
        g.load_level(0);
        Some(g)
    }

    /// New session from scratch (same map set and monster flag), like relaunching the binary.
    pub fn reset_session(&mut self) {
        self.game_over = false;
        self.won = false;
        self.current_level = 0;
        self.score = 0;
        self.lives = 4;
        self.life_lost = false;
        self.dot_eaten = false;
        self.level_completed = false;
        self.bust_paused = false;
        self.bust_pause_until = None;
        self.pending_respawn = false;
        self.load_level(0);
    }

    pub fn load_level(&mut self, level: usize) {
        if level >= self.maps.len() {
            self.won = true;
            return;
        }
        self.current_level = level;
        self.current_map.clone_from(&self.maps[level]);
        self.current_speed_modifier = self.current_map.speed_modifier;
        self.place_player();
        self.current_map.eat_dot(self.player.x, self.player.y);
        self.place_monsters();
    }

    fn place_player(&mut self) {
        if let Some(p) = self.current_map.player_start {
            self.player = Player::new(p.x, p.y);
            return;
        }
        if let Some(pos) = self.random_walkable(None) {
            self.player = Player::new(pos.x, pos.y);
            return;
        }
        self.player = Player::new(1, 1);
    }

    fn place_monsters(&mut self) {
        if self.disable_monsters {
            self.monsters.clear();
            return;
        }

        let mut num = self.current_map.monster_count;
        if num < 0 {
            num = 0;
        }
        if num == 0 {
            self.monsters.clear();
            return;
        }

        let mut used: HashSet<(i32, i32)> = HashSet::new();
        used.insert((self.player.x, self.player.y));
        let dist_map = build_distance_map(&self.current_map, self.player.x, self.player.y);

        let mut monsters = Vec::new();
        let mut start_idx = 0usize;

        for i in 0..num as usize {
            let mut found = false;
            let mut x = 0i32;
            let mut y = 0i32;

            if start_idx < self.current_map.monster_starts.len() {
                let pos = self.current_map.monster_starts[start_idx];
                start_idx += 1;
                if !self.current_map.is_wall(pos.x, pos.y) && used.insert((pos.x, pos.y)) {
                    x = pos.x;
                    y = pos.y;
                    found = true;
                }
            }

            if !found {
                if let Some(pos) = self.random_walkable_with_min_distance(
                    &used,
                    &dist_map,
                    DEFAULT_MIN_MONSTER_DISTANCE,
                ) {
                    used.insert((pos.x, pos.y));
                    x = pos.x;
                    y = pos.y;
                    found = true;
                } else if let Some(pos) = self.random_walkable(Some(&used)) {
                    used.insert((pos.x, pos.y));
                    x = pos.x;
                    y = pos.y;
                    found = true;
                }
            }

            if !found {
                continue;
            }

            let dir = match i % 4 {
                0 => Direction::Up,
                1 => Direction::Down,
                2 => Direction::Left,
                _ => Direction::Right,
            };
            monsters.push(Monster::new(x, y, dir));
        }

        self.monsters = monsters;
    }

    fn random_walkable_with_min_distance(
        &self,
        exclude: &HashSet<(i32, i32)>,
        dist_map: &[i32],
        min_dist: i32,
    ) -> Option<StartPos> {
        let w = self.current_map.width;
        let mut count = 0usize;
        let mut chosen = None;
        let mut rng = rand::rng();
        for y in 0..self.current_map.height as i32 {
            for x in 0..self.current_map.width as i32 {
                if self.current_map.is_wall(x, y) {
                    continue;
                }
                if dist_map[y as usize * w + x as usize] < min_dist {
                    continue;
                }
                if exclude.contains(&(x, y)) {
                    continue;
                }
                count += 1;
                // Reservoir sample so we never materialize the candidate list.
                if rng.random_range(0..count) == 0 {
                    chosen = Some(StartPos { x, y });
                }
            }
        }
        chosen
    }

    fn random_walkable(&self, exclude: Option<&HashSet<(i32, i32)>>) -> Option<StartPos> {
        let mut count = 0usize;
        let mut chosen = None;
        let mut rng = rand::rng();
        for y in 0..self.current_map.height as i32 {
            for x in 0..self.current_map.width as i32 {
                if self.current_map.is_wall(x, y) {
                    continue;
                }
                if exclude.is_some_and(|ex| ex.contains(&(x, y))) {
                    continue;
                }
                count += 1;
                if rng.random_range(0..count) == 0 {
                    chosen = Some(StartPos { x, y });
                }
            }
        }
        chosen
    }

    /// One simulation tick (same order as Go `Game.Update`).
    pub fn update(&mut self, now: Instant) {
        if self.game_over || self.won {
            return;
        }

        self.life_lost = false;
        self.bust_paused = false;

        if self.pending_respawn {
            if let Some(until) = self.bust_pause_until
                && now < until
            {
                self.bust_paused = true;
                return;
            }
            self.pending_respawn = false;
            self.place_player();
            self.place_monsters();
        }

        let old_monster_pos: Vec<(i32, i32)> = self.monsters.iter().map(|m| (m.x, m.y)).collect();
        let old_player_x = self.player.x;
        let old_player_y = self.player.y;

        self.player.move_on_map(&self.current_map);

        if self.current_map.eat_dot(self.player.x, self.player.y) {
            let base_score = 10;
            self.score += (base_score as f64 * self.current_speed_modifier).round() as i32;
            self.dot_eaten = true;
        } else {
            self.dot_eaten = false;
        }

        let monsters_snapshot = self.monsters.clone();
        for i in 0..self.monsters.len() {
            let m = &self.current_map;
            let px = self.player.x;
            let py = self.player.y;
            self.monsters[i].move_on_map(i, m, px, py, &monsters_snapshot);
        }

        for (i, monster) in self.monsters.iter().enumerate() {
            if self.player.x == monster.x && self.player.y == monster.y {
                self.lives -= 1;
                if self.lives <= 0 {
                    self.game_over = true;
                    self.life_lost = false;
                } else {
                    self.life_lost = true;
                    self.bust_paused = true;
                    self.pending_respawn = true;
                    self.bust_pause_until = Some(now + Duration::from_secs(1));
                }
                return;
            }

            let (omx, omy) = old_monster_pos[i];
            if self.player.x == omx
                && self.player.y == omy
                && monster.x == old_player_x
                && monster.y == old_player_y
            {
                self.monsters[i].x = self.player.x;
                self.monsters[i].y = self.player.y;
                self.lives -= 1;
                if self.lives <= 0 {
                    self.game_over = true;
                    self.life_lost = false;
                } else {
                    self.life_lost = true;
                    self.bust_paused = true;
                    self.pending_respawn = true;
                    self.bust_pause_until = Some(now + Duration::from_secs(1));
                }
                return;
            }
        }

        if self.current_map.dots_remaining == 0 {
            self.level_completed = true;
        }
    }

    pub fn handle_input_char(&mut self, c: char) {
        match c {
            'w' | 'W' => self.player.set_direction(Direction::Up),
            's' | 'S' => self.player.set_direction(Direction::Down),
            'a' | 'A' => self.player.set_direction(Direction::Left),
            'd' | 'D' => self.player.set_direction(Direction::Right),
            'q' | 'Q' => self.game_over = true,
            _ => {}
        }
    }
}
