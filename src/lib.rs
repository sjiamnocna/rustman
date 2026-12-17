//! Rustman — Bevy front-end to grid Pac logic from Gopucha.
//!
//! Domains: [`movement`] (grid dirs), [`map`] (levels), [`actors`] (entities), [`gameplay`] (rules), [`wall_materials`] (procedural wall look from map metadata).

pub mod actors;
pub mod dot_tokens;
pub mod gameplay;
pub mod map;
pub mod movement;
pub mod scoreboard;
pub mod wall_materials;

pub use gameplay::Game;
