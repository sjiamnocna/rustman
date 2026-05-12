//! Rustman — Bevy front-end to grid Pac logic from Gopucha.
//!
//! Domains: [`movement`] (grid dirs), [`map`] (levels), [`actors`] (entities), [`gameplay`] (rules).

pub mod actors;
pub mod gameplay;
pub mod map;
pub mod movement;

pub use gameplay::Game;
