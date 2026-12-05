//! Assetto Corsa EVO telemetry adapter.
//!
//! The game publishes three read-only Windows memory-mapped files:
//! `Local\acevo_pmf_physics`, `Local\acevo_pmf_graphics` and `Local\acevo_pmf_static`.
//!
//! * [`raw`] mirrors the game's structures byte for byte (no unit conversion, no allocation).
//! * [`text`] decodes the fixed-size `char[N]` fields.
//! * [`shm`] opens and reads the mappings (Windows only).
//!
//! Layout details and the packing divergence for the graphics page are documented in
//! `docs/acevo_shared_memory_layout.md` and in [`raw`].

pub mod raw;
#[cfg(windows)]
pub mod shm;
pub mod text;

pub use raw::{
    AssistsState, DamageState, Electronics, GraphicsPageNatural, GraphicsPagePacked4, GraphicsView,
    Instrumentation, PhysicsPage, PitInfo, RawPage, SessionState, StaticPage, TimingState, TyreState,
};
