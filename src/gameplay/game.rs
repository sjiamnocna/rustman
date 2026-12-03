//! Session state: levels, lives, scoring, input (`internal/gameplay/game.go`).

use std::time::Instant;

use crate::{
    actors::{Monster, Player},
    map::GameMap,
    movement::Direction,
};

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
    pub(crate) bust_pause_until: Option<Instant>,
    pub(crate) pending_respawn: bool,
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

    /// New session from scratch (same map set and monster flag).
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
