//! Pure steering-assist mathematics for WheelJoy: smoothers, assist algorithms and learners.
//!
//! This crate is the porting target of the Advanced Gamepad Assist (AGA) Lua math.
//! Rules (see `AGENTS.md`): no I/O, no `unsafe`, no OS dependencies, no allocations
//! in the 500 Hz hot loop. All angles in degrees unless a raw shared-memory struct
//! mirrors the game (radians); units are always part of the identifier
//! (`speed_mps`, `slip_angle_deg`, ...).

/// Placeholder version check so the crate has a trivial unit test.
#[cfg(test)]
mod tests {
    #[test]
    fn crate_compiles() {
        assert_eq!(1 + 1, 2);
    }
}
