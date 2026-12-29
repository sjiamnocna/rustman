//! Streak scoring: a run of consecutive dots leaves a glowing trail and drops
//! the run length as a pick-up number on the last dot eaten.
//!
//! A streak counts ticks where the player ate a dot; one tick without a dot ends
//! it. Runs of [`STREAK_MIN`] or more drag a [`StreakReward`] onto the board —
//! walking over it banks `points` (the run length) on top of the dot score.
//!
//! The number is not on the board when the run ends: the render layer first plays
//! its bolt along the run and calls [`Game::drop_reward`] when it lands, so the
//! countdown only starts once the player can actually see the number.

use super::game::Game;

/// Shortest run that pays out ("more than five dots in a row").
pub const STREAK_MIN: usize = 6;

/// One point is taken off a lying number every this many ticks.
pub const REWARD_DECAY_TICKS: u32 = 4;

/// A run that just ended; the render layer turns it into a bolt of light along
/// its cells and drops the number on the last one when the bolt lands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FinishedStreak {
    pub cells: Vec<(i32, i32)>,
    pub points: i32,
    /// Links the trail to the number it drops, so the trail can end with it.
    pub id: u32,
}

/// The number left on the trail; stepping on it banks `points`.
///
/// It counts down while it lies there: one point every [`REWARD_DECAY_TICKS`]
/// ticks. A number that reaches zero disappears without paying anything. Lying
/// there starts when the render layer drops it, not when the run ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreakReward {
    pub x: i32,
    pub y: i32,
    pub points: i32,
    /// Ticks since the run dropped it.
    pub age: u32,
    /// The [`FinishedStreak`] that dropped it; the trail under it ends when it does.
    pub id: u32,
}

impl Game {
    /// Streak bookkeeping for one tick, called after the player moved.
    pub(crate) fn track_streak(&mut self, ate_dot: bool) {
        if ate_dot {
            self.streak_cells.push((self.player.x, self.player.y));
        } else if !self.streak_cells.is_empty() {
            self.finish_streak();
        }
    }

    fn finish_streak(&mut self) {
        let cells = std::mem::take(&mut self.streak_cells);
        if cells.len() < STREAK_MIN {
            return;
        }
        let points = cells.len() as i32;
        let id = self.next_streak_id;
        self.next_streak_id += 1;
        self.finished_streaks
            .push(FinishedStreak { cells, points, id });
    }

    /// Put the run's number on the board, starting its countdown.
    ///
    /// The render layer calls this once the bolt has crossed the run: the number
    /// appears — and starts aging — only after the animation has played.
    pub fn drop_reward(&mut self, run: &FinishedStreak) {
        let Some(&(x, y)) = run.cells.last() else {
            return;
        };
        self.rewards.push(StreakReward {
            x,
            y,
            points: run.points,
            age: 0,
            id: run.id,
        });
    }

    /// Age the lying numbers: every other tick costs a point, and a number that
    /// runs out of points is gone for good.
    pub(crate) fn age_rewards(&mut self) {
        let mut kept = Vec::with_capacity(self.rewards.len());
        for mut reward in self.rewards.drain(..) {
            reward.age += 1;
            if reward.age % REWARD_DECAY_TICKS == 0 {
                reward.points -= 1;
            }
            if reward.points > 0 {
                kept.push(reward);
            }
        }
        self.rewards = kept;
    }

    /// Bank a number the player is standing on.
    pub(crate) fn collect_reward(&mut self) {
        let (x, y) = (self.player.x, self.player.y);
        let Some(i) = self.rewards.iter().position(|r| r.x == x && r.y == y) else {
            return;
        };
        let reward = self.rewards.remove(i);
        self.score += reward.points;
        self.bonus_score += reward.points;
    }
}

#[cfg(test)]
mod tests {
    use super::REWARD_DECAY_TICKS;
    use crate::gameplay::Game;
    use crate::map::load_maps_from_str;
    use std::time::{Duration, Instant};

    /// One row of dots with the player at the left end; no monsters.
    fn corridor_game() -> Game {
        let maps = load_maps_from_str("P-------\n").expect("map parses");
        Game::new(maps, true).expect("non-empty maps")
    }

    fn tick(game: &mut Game, n: usize) {
        let mut now = Instant::now();
        for _ in 0..n {
            game.update(now);
            now += Duration::from_millis(250);
        }
    }

    /// What the render layer does once a run's bolt has landed.
    fn land_bolts(game: &mut Game) {
        let pending = std::mem::take(&mut game.finished_streaks);
        for run in &pending {
            game.drop_reward(run);
        }
    }

    #[test]
    fn short_runs_earn_nothing() {
        let mut game = corridor_game();
        tick(&mut game, 4);
        game.handle_input_char('a'); // turn around, no dot on the way back
        tick(&mut game, 1);
        assert_eq!(game.streak_cells.len(), 0);
        assert_eq!(game.rewards.len(), 0);
        assert_eq!(game.finished_streaks.len(), 0);
    }

    #[test]
    fn the_number_waits_for_its_bolt_to_land() {
        let mut game = corridor_game();
        tick(&mut game, 7); // dots at x = 1..=7
        assert_eq!(game.finished_streaks.len(), 0, "the run is still going");
        tick(&mut game, 1); // stuck against the right wall: no dot, run ends
        assert_eq!(game.streak_cells.len(), 0);
        assert_eq!(game.finished_streaks.len(), 1);
        assert_eq!(
            game.rewards.len(),
            0,
            "the number is not on the board before its bolt has run"
        );

        let run = game.finished_streaks[0].clone();
        assert_eq!((run.points, run.cells.len()), (7, 7), "the run length pays");
        game.drop_reward(&run);
        let reward = game.rewards[0];
        assert_eq!((reward.x, reward.y, reward.points), (7, 0, 7));
        assert_eq!(
            (reward.age, reward.id),
            (0, run.id),
            "landing starts the countdown and keeps the run's id"
        );
        assert_eq!(game.score, 70, "seven dots at ten points each");
        assert_eq!(game.bonus_score, 0, "the drop pays only once eaten");
    }

    #[test]
    fn a_number_landing_under_the_player_is_eaten_at_once() {
        let mut game = corridor_game();
        tick(&mut game, 8); // run ends with the player still on the last dot
        land_bolts(&mut game);
        assert_eq!(game.rewards.len(), 1, "the number lands under the player");
        tick(&mut game, 1);
        assert_eq!(game.rewards.len(), 0, "the next tick swallows it");
        assert_eq!(game.bonus_score, 7);
    }

    #[test]
    fn walking_onto_the_number_banks_the_points() {
        let mut game = corridor_game();
        tick(&mut game, 8); // run ends, the bolt starts
        game.handle_input_char('a');
        tick(&mut game, 1); // step off the last dot, so it is not eaten on landing
        land_bolts(&mut game); // the number drops at (7,0)
        assert_eq!(game.rewards.len(), 1, "the number lies there");
        game.handle_input_char('d');
        tick(&mut game, 1); // back onto it
        assert_eq!(game.rewards.len(), 0, "the number was eaten");
        assert_eq!(game.score, 70 + 7, "the dots plus the whole run length");
        assert_eq!(game.bonus_score, 7);
    }

    #[test]
    fn an_uncatched_number_counts_down_and_vanishes() {
        let mut game = corridor_game();
        tick(&mut game, 8); // run of seven ends
        game.handle_input_char('a');
        tick(&mut game, 1); // walk off, so the number can lie there
        land_bolts(&mut game);
        let decay = REWARD_DECAY_TICKS as usize;
        tick(&mut game, decay); // one decay: a single point gone
        assert_eq!(game.rewards.len(), 1, "still worth picking up");
        assert_eq!(game.rewards[0].points, 6);
        tick(&mut game, decay * 6); // the rest of the countdown
        assert_eq!(game.rewards.len(), 0, "a number nobody caught is gone");
        assert_eq!(game.score, 70, "only the dots paid");
        assert_eq!(game.bonus_score, 0);
    }

    #[test]
    fn already_eaten_cells_do_not_extend_a_run() {
        let mut game = corridor_game();
        tick(&mut game, 8);
        game.handle_input_char('a');
        tick(&mut game, 3); // back over eaten cells: no dots
        assert_eq!(game.streak_cells.len(), 0);
        game.handle_input_char('d');
        tick(&mut game, 1);
        assert_eq!(game.streak_cells.len(), 0);
        assert_eq!(
            game.finished_streaks.len(),
            1,
            "the finished run is untouched"
        );
    }

    #[test]
    fn loading_a_level_clears_the_run() {
        let mut game = corridor_game();
        tick(&mut game, 8);
        land_bolts(&mut game);
        assert_eq!(game.rewards.len(), 1);
        game.load_level(0);
        assert_eq!(game.streak_cells.len(), 0);
        assert_eq!(game.rewards.len(), 0);
        assert_eq!(game.finished_streaks.len(), 0);
    }
}
