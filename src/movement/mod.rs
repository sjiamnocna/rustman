//! Grid-facing directions and step deltas (matches Go `internal/actors/consts.go`).

mod direction;

pub use direction::{direction_delta, Direction, ALL_CARDINALS};
