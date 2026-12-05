//! Telemetry access for WheelJoy.
//!
//! Defines the `TelemetrySource` trait and the normalized `VehicleState`
//! (angles in degrees, wheel order `[FL, FR, RL, RR]`). Concrete adapters live in
//! the `acevo/` module (Assetto Corsa EVO shared memory, Win32 MMF, read-only,
//! `unsafe` allowed here per `AGENTS.md` §4) and the `replay/` module. The
//! shared-memory structs and mapping are specified in `docs/tasks/002-*.md`.
//!
//! This crate currently carries the raw AC EVO shared-memory mirror (`acevo::raw`), the
//! `char[N]` decoding helper (`acevo::text`), the read-only mapping reader
//! (`acevo::shm`, Windows only) and the `.wjrec` recording container (`recording`). The
//! normalized `VehicleState` and the `TelemetrySource` trait arrive with a later task.

pub mod acevo;
pub mod recording;
