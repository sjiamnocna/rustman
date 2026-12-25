//! One simulation tick: move, score, collide, level clear.

use std::time::{Duration, Instant};

use crate::actors::Monster;

use super::game::Game;

impl Game {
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

        // Collect first: a number dropped at the end of this tick must not be
        // swallowed by the player before it has appeared on the board.
        self.collect_reward();
        self.track_streak(self.dot_eaten);
        self.age_rewards();

        let px = self.player.x;
        let py = self.player.y;
        for i in 0..self.monsters.len() {
            // Live positions: later monsters see earlier ones already stepped / bounced.
            Monster::move_among(&mut self.monsters, i, &self.current_map, px, py);
        }

        if self.resolve_collisions(now, &old_monster_pos, old_player_x, old_player_y) {
            return;
        }

        if self.current_map.dots_remaining == 0 {
            self.level_completed = true;
        }
    }

    /// Returns `true` if a life was lost / game ended (caller should stop the tick).
    fn resolve_collisions(
        &mut self,
        now: Instant,
        old_monster_pos: &[(i32, i32)],
        old_player_x: i32,
        old_player_y: i32,
    ) -> bool {
        for (i, monster) in self.monsters.iter().enumerate() {
            if self.player.x == monster.x && self.player.y == monster.y {
                self.apply_life_loss(now);
                return true;
            }

            let (omx, omy) = old_monster_pos[i];
            if self.player.x == omx
                && self.player.y == omy
                && monster.x == old_player_x
                && monster.y == old_player_y
            {
                self.monsters[i].x = self.player.x;
                self.monsters[i].y = self.player.y;
                self.apply_life_loss(now);
                return true;
            }
        }
        false
    }

    fn apply_life_loss(&mut self, now: Instant) {
        self.streak_cells.clear();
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
    }
}
