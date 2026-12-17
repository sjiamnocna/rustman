//! Player / monster spawn placement for a loaded level.

use std::collections::HashSet;

use rand::RngExt;

use crate::{
    actors::{Monster, Player},
    map::StartPos,
    movement::Direction,
};

use super::distance::build_distance_map;
use super::game::Game;

const DEFAULT_MIN_MONSTER_DISTANCE: i32 = 5;

impl Game {
    pub(crate) fn place_player(&mut self) {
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

    pub(crate) fn place_monsters(&mut self) {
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
            let Some((x, y)) = self.pick_monster_cell(&mut used, &dist_map, &mut start_idx) else {
                continue;
            };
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

    fn pick_monster_cell(
        &self,
        used: &mut HashSet<(i32, i32)>,
        dist_map: &[i32],
        start_idx: &mut usize,
    ) -> Option<(i32, i32)> {
        if *start_idx < self.current_map.monster_starts.len() {
            let pos = self.current_map.monster_starts[*start_idx];
            *start_idx += 1;
            if !self.current_map.is_wall(pos.x, pos.y) && used.insert((pos.x, pos.y)) {
                return Some((pos.x, pos.y));
            }
        }

        if let Some(pos) =
            self.random_walkable_with_min_distance(used, dist_map, DEFAULT_MIN_MONSTER_DISTANCE)
        {
            used.insert((pos.x, pos.y));
            return Some((pos.x, pos.y));
        }
        if let Some(pos) = self.random_walkable(Some(used)) {
            used.insert((pos.x, pos.y));
            return Some((pos.x, pos.y));
        }
        None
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
}
