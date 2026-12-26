//! Gameplay domain: one match / session orchestration.

mod distance;
mod game;
mod placement;
mod streak;
mod tick;

pub use game::Game;
pub use streak::{FinishedStreak, REWARD_DECAY_TICKS, STREAK_MIN, StreakReward};
