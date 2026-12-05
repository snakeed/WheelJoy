//! Telemetry access for WheelJoy.
//!
//! Defines the `TelemetrySource` trait and the normalized `VehicleState`
//! (angles in degrees, wheel order `[FL, FR, RL, RR]`). Concrete adapters live in
//! the `acevo/` module (Assetto Corsa EVO shared memory, Win32 MMF, read-only,
//! `unsafe` allowed here per `AGENTS.md` §4) and the `replay/` module. The
//! shared-memory structs and mapping are specified in `docs/tasks/002-*.md`.
//!
//! This crate currently only carries the crate-level contract; the trait and
//! `VehicleState` arrive with task 002.

/// Placeholder version check so the crate has a trivial unit test.
#[cfg(test)]
mod tests {
    #[test]
    fn crate_compiles() {
        assert_eq!(2 + 2, 4);
    }
}
