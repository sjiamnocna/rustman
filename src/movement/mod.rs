//! Grid-facing directions and step deltas (matches Go `internal/actors/consts.go`).

mod direction;

pub use direction::{ALL_CARDINALS, Direction, direction_delta};
