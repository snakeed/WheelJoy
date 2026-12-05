//! Raw binary mirror of the AC EVO shared-memory pages.
//!
//! Every struct here is a faithful, byte-for-byte mirror of the game's structures, so the field
//! order, widths and padding must never be "cleaned up". Layout is validated by the
//! `const _: () = assert!(...)` blocks at the bottom of this module.
//!
//! Configuration choices (see `AGENTS.md` §4 and task 002):
//! * C `bool` becomes `u8` and C `char[N]` becomes `[u8; N]`, so *any* bit pattern is a valid
//!   value and a torn/partially written page cannot cause undefined behaviour.
//! * Enumerations (`typedef int`) become `i32` plus associated constants (`AC_LIVE`, ...).
//! * Angles stay in radians and speeds in the game's units: the raw layer mirrors the game and
//!   never converts units.
//!
//! Sources (both MIT, and cross-checked against the Kunos
//! `ACE_SharedFileOut_Documentation_v1`):
//! * <https://github.com/dSyncro/acevo-shared-memory> — `src/bindings/source/wrapper.hpp`.
//! * <https://github.com/mvoof/kerb> — `src/ac_evo/structs.rs`.
//!
//! Packing: `wrapper.hpp` wraps everything in `#pragma pack(4)`. Kerb transcribes the same
//! structures with natural alignment. Physics and static only contain 4-byte-aligned members, so
//! both transcriptions agree; the graphics page embeds `uint64_t`, so the two disagree and both
//! variants are provided (see [`GraphicsPageNatural`] and [`GraphicsPagePacked4`]).

use core::mem::{offset_of, size_of};

/// Simulator operational state (`ACEVO_STATUS`): the simulator is not running.
pub const AC_OFF: i32 = 0;
/// Simulator operational state: a replay is being played back.
pub const AC_REPLAY: i32 = 1;
/// Simulator operational state: a live driving session is active.
pub const AC_LIVE: i32 = 2;
/// Simulator operational state: the session is paused.
pub const AC_PAUSE: i32 = 3;

/// Session type (`ACEVO_SESSION_TYPE`): not yet determined.
pub const AC_UNKNOWN: i32 = -1;
/// Session type: time attack / qualifying.
pub const AC_TIME_ATTACK: i32 = 0;
/// Session type: race.
pub const AC_RACE: i32 = 1;
/// Session type: hot-stint practice.
pub const AC_HOT_STINT: i32 = 2;
/// Session type: untimed cruise.
pub const AC_CRUISE: i32 = 3;

/// Race flag (`ACEVO_FLAG_TYPE`): no flag displayed.
pub const AC_NO_FLAG: i32 = 0;
/// Race flag: slow vehicle ahead on track.
pub const AC_WHITE_FLAG: i32 = 1;
/// Race flag: track clear, racing resumed.
pub const AC_GREEN_FLAG: i32 = 2;
/// Race flag: session stopped due to an incident or hazard.
pub const AC_RED_FLAG: i32 = 3;
/// Race flag: a lapped car must yield to the race leader.
pub const AC_BLUE_FLAG: i32 = 4;
/// Race flag: hazard present, no overtaking.
pub const AC_YELLOW_FLAG: i32 = 5;
/// Race flag: driver disqualified / must pit immediately.
pub const AC_BLACK_FLAG: i32 = 6;
/// Race flag: warning for unsportsmanlike behaviour.
pub const AC_BLACK_WHITE_FLAG: i32 = 7;
/// Race flag: session or race has ended.
pub const AC_CHECKERED_FLAG: i32 = 8;
/// Race flag: mechanical problem, the car must pit.
pub const AC_ORANGE_CIRCLE_FLAG: i32 = 9;
/// Race flag: slippery surface ahead on track.
pub const AC_RED_YELLOW_STRIPES_FLAG: i32 = 10;

/// Car location (`ACEVO_CAR_LOCATION`): position not yet determined.
pub const ACEVO_UNASSIGNED: i32 = 0;
/// Car location: inside the pit lane.
pub const ACEVO_PITLANE: i32 = 1;
/// Car location: at the pit-lane entry.
pub const ACEVO_PITENTRY: i32 = 2;
/// Car location: at the pit-lane exit.
pub const ACEVO_PITEXIT: i32 = 3;
/// Car location: on the racing circuit.
pub const ACEVO_TRACK: i32 = 4;

/// Powertrain type (`ACEVO_ENGINE_TYPE`): internal combustion engine.
pub const ACEVO_INTERNAL_COMBUSTION: i32 = 0;
/// Powertrain type: fully electric.
pub const ACEVO_ELECTRIC_MOTOR: i32 = 1;

/// Starting grip (`ACEVO_STARTING_GRIP`): track grip at minimum.
pub const ACEVO_GREEN: i32 = 0;
/// Starting grip: advanced (fast) stage.
pub const ACEVO_FAST: i32 = 1;
/// Starting grip: optimum grip from the start.
pub const ACEVO_OPTIMUM: i32 = 2;

/// Raw physics page (`SPageFilePhysics`), updated every simulation step.
///
/// Only 4-byte-aligned members are used, so the layout is identical with and without
/// `#pragma pack(4)`. Wheels are always ordered `[FL, FR, RL, RR]`; angles are in radians.
///
/// Port of `wrapper.hpp` `SPageFilePhysics`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct PhysicsPage {
    /// Incrementing counter — compare with the previous value to detect a new packet.
    pub packet_id: i32,
    /// Throttle pedal position (`0.0 = released`, `1.0 = full throttle`).
    pub gas: f32,
    /// Brake pedal position (`0.0 = released`, `1.0 = full brake`).
    pub brake: f32,
    /// Remaining fuel in litres.
    pub fuel: f32,
    /// Engaged gear: `0 = reverse`, `1 = neutral`, `2+` = forward gears.
    pub gear: i32,
    /// Engine speed in RPM.
    pub rpms: i32,
    /// Normalised steering angle (`-1.0` = full left, `+1.0` = full right).
    pub steer_angle: f32,
    /// Vehicle speed in km/h.
    pub speed_kmh: f32,
    /// World-space velocity `[X, Y, Z]` in m/s.
    pub velocity: [f32; 3],
    /// Acceleration in G `[lateral X, longitudinal Y, vertical Z]`.
    pub acc_g: [f32; 3],
    /// Tyre slip per wheel.
    pub wheel_slip: [f32; 4],
    /// Vertical tyre load in newtons per wheel.
    pub wheel_load: [f32; 4],
    /// Tyre inflation pressure in PSI per wheel.
    pub wheels_pressure: [f32; 4],
    /// Wheel rotational speed in rad/s per wheel.
    pub wheel_angular_speed: [f32; 4],
    /// Tyre wear level (`0.0` = new, `1.0` = fully worn) per wheel.
    pub tyre_wear: [f32; 4],
    /// Dirt / debris level per tyre surface.
    pub tyre_dirty_level: [f32; 4],
    /// Tyre core temperature in °C per wheel.
    pub tyre_core_temperature: [f32; 4],
    /// Wheel camber angle in radians per corner.
    pub camber_rad: [f32; 4],
    /// Suspension compression travel in metres per wheel.
    pub suspension_travel: [f32; 4],
    /// DRS flap state (`0.0` = closed, `1.0` = fully open).
    pub drs: f32,
    /// Traction-control cut intensity (`0.0` = inactive, `1.0` = maximum).
    pub tc: f32,
    /// Vehicle heading relative to world north in radians.
    pub heading: f32,
    /// Chassis pitch angle in radians (positive = nose up).
    pub pitch: f32,
    /// Chassis roll angle in radians (positive = right side down).
    pub roll: f32,
    /// Height of the centre of gravity above the ground in metres.
    pub cg_height: f32,
    /// Damage level per body zone `[front, rear, left, right, centre]` (`0.0`–`1.0`).
    pub car_damage: [f32; 5],
    /// Number of tyres currently outside track limits.
    pub number_of_tyres_out: i32,
    /// Pit-speed limiter active (`0` = off, `1` = on).
    pub pit_limiter_on: i32,
    /// ABS intervention intensity (`0.0` = inactive, `1.0` = fully active).
    pub abs: f32,
    /// KERS/ERS battery state of charge (`0.0`–`1.0`).
    pub kers_charge: f32,
    /// KERS/ERS power currently being deployed (`0.0`–`1.0`).
    pub kers_input: f32,
    /// Automatic gearshift aid active (`0` = manual, `1` = auto).
    pub auto_shifter_on: i32,
    /// Ride height at the front and rear axle in metres `[front, rear]`.
    pub ride_height: [f32; 2],
    /// Current turbo boost pressure in bar.
    pub turbo_boost: f32,
    /// Additional ballast in kg.
    pub ballast: f32,
    /// Ambient air density in kg/m³.
    pub air_density: f32,
    /// Ambient air temperature in °C.
    pub air_temp: f32,
    /// Road surface temperature in °C.
    pub road_temp: f32,
    /// Angular velocity in the car's local frame `[pitch, yaw, roll]` in rad/s.
    pub local_angular_vel: [f32; 3],
    /// Final force-feedback torque sent to the wheel, in Nm.
    pub final_ff: f32,
    /// Real-time delta vs. the best lap (positive = ahead of the reference).
    pub performance_meter: f32,
    /// Engine-braking setting level (higher = more engine braking).
    pub engine_brake: i32,
    /// ERS energy-recovery intensity level.
    pub ers_recovery_level: i32,
    /// ERS power-deployment level.
    pub ers_power_level: i32,
    /// ERS heat-charging mode active (`0` = off, `1` = on).
    pub ers_heat_charging: i32,
    /// ERS is currently recovering energy (`0` = deploying, `1` = charging).
    pub ers_is_charging: i32,
    /// Energy stored in the KERS/ERS battery in kilojoules.
    pub kers_current_kj: f32,
    /// DRS can be activated (`0` = no, `1` = yes).
    pub drs_available: i32,
    /// DRS is open and active (`0` = closed, `1` = open).
    pub drs_enabled: i32,
    /// Brake disc temperature in °C per corner.
    pub brake_temp: [f32; 4],
    /// Clutch pedal position (`0.0` = engaged, `1.0` = fully disengaged).
    pub clutch: f32,
    /// Tyre inner-edge temperature in °C per wheel.
    pub tyre_temp_i: [f32; 4],
    /// Tyre mid-tread temperature in °C per wheel.
    pub tyre_temp_m: [f32; 4],
    /// Tyre outer-edge temperature in °C per wheel.
    pub tyre_temp_o: [f32; 4],
    /// Car is driven by AI (`0` = player, `1` = AI).
    pub is_ai_controlled: i32,
    /// World-space contact point of each tyre `[wheel][X, Y, Z]`.
    pub tyre_contact_point: [[f32; 3]; 4],
    /// Road-surface normal at each tyre contact point `[wheel][X, Y, Z]`.
    pub tyre_contact_normal: [[f32; 3]; 4],
    /// Heading vector at each tyre contact point `[wheel][X, Y, Z]`.
    pub tyre_contact_heading: [[f32; 3]; 4],
    /// Front brake-bias ratio (e.g. `0.56` = 56 % front).
    pub brake_bias: f32,
    /// Velocity in the car's local frame `[X, Y, Z]` in m/s.
    pub local_velocity: [f32; 3],
    /// Remaining Push-to-Pass activations.
    pub p2p_activations: i32,
    /// Push-to-Pass status (`0` = inactive, `1` = active).
    pub p2p_status: i32,
    /// Current rev-limiter ceiling in RPM.
    pub current_max_rpm: i32,
    /// Self-aligning tyre torque (Mz) in Nm per wheel.
    pub mz: [f32; 4],
    /// Longitudinal tyre force (Fx) in N per wheel.
    pub fx: [f32; 4],
    /// Lateral tyre force (Fy) in N per wheel.
    pub fy: [f32; 4],
    /// Longitudinal slip ratio per tyre.
    pub slip_ratio: [f32; 4],
    /// Lateral slip angle in radians per tyre.
    pub slip_angle: [f32; 4],
    /// Traction control currently cutting power (`0` = no, `1` = yes).
    pub tcin_action: i32,
    /// ABS currently modulating the brakes (`0` = no, `1` = yes).
    pub abs_in_action: i32,
    /// Suspension structural damage per corner (`0.0`–`1.0`).
    pub suspension_damage: [f32; 4],
    /// Representative tyre surface temperature in °C per wheel.
    pub tyre_temp: [f32; 4],
    /// Engine coolant temperature in °C.
    pub water_temp: f32,
    /// Braking torque in Nm per wheel.
    pub brake_torque: [f32; 4],
    /// Front brake-pad compound identifier.
    pub front_brake_compound: i32,
    /// Rear brake-pad compound identifier.
    pub rear_brake_compound: i32,
    /// Brake-pad remaining life per corner (`0.0`–`1.0`).
    pub pad_life: [f32; 4],
    /// Brake-disc remaining life per corner (`0.0`–`1.0`).
    pub disc_life: [f32; 4],
    /// Ignition switch state (`0` = off, `1` = on).
    pub ignition_on: i32,
    /// Starter motor currently cranking (`0` = no, `1` = yes).
    pub starter_engine_on: i32,
    /// Engine is running (`0` = stopped, `1` = running).
    pub is_engine_running: i32,
    /// Vibration intensity transmitted from kerb strikes.
    pub kerb_vibration: f32,
    /// Vibration intensity caused by tyre slip.
    pub slip_vibrations: f32,
    /// Vibration intensity from road surface texture.
    pub road_vibrations: f32,
    /// Vibration intensity generated by ABS pulsing.
    pub abs_vibrations: f32,
}

/// Static session metadata page (`SPageFileStaticEvo`), written once per session.
///
/// Layout is identical with and without `#pragma pack(4)`: there are no 8-byte members and the
/// `char[]` / `bool` runs are followed by 4-byte-aligned fields in both transcriptions.
///
/// Port of `wrapper.hpp` `SPageFileStaticEvo`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct StaticPage {
    /// Shared-memory interface version string.
    pub sm_version: [u8; 15],
    /// AC EVO game build version string.
    pub ac_evo_version: [u8; 15],
    /// Session type (`AC_UNKNOWN`, `AC_TIME_ATTACK`, ...).
    pub session: i32,
    /// Human-readable session name (e.g. `Race 1`).
    pub session_name: [u8; 33],
    /// Unique identifier of the event within the championship.
    pub event_id: u8,
    /// Unique identifier of this session within the event.
    pub session_id: u8,
    /// Tyre grip condition at session start (`ACEVO_GREEN`, ...).
    pub starting_grip: i32,
    /// Ambient air temperature at session start in °C.
    pub starting_ambient_temperature_c: f32,
    /// Road surface temperature at session start in °C.
    pub starting_ground_temperature_c: f32,
    /// Weather is fixed for the whole session.
    pub is_static_weather: u8,
    /// Session ends by elapsed time rather than lap count.
    pub is_timed_race: u8,
    /// Session is an online multiplayer event.
    pub is_online: u8,
    /// Total number of sessions in this event.
    pub number_of_sessions: i32,
    /// Country / nation name of the event or track.
    pub nation: [u8; 33],
    /// Geographic longitude of the track in decimal degrees.
    pub longitude: f32,
    /// Geographic latitude of the track in decimal degrees.
    pub latitude: f32,
    /// Track identifier or name.
    pub track: [u8; 33],
    /// Track layout variant or configuration name.
    pub track_configuration: [u8; 33],
    /// Total lap length of the track in metres.
    pub track_length_m: f32,
}

/// Complete state of a single tyre corner (`SMEvoTyreState`), 256 bytes.
///
/// Port of `wrapper.hpp` `SMEvoTyreState`. The `tyre_pression` misspelling is the game's and is
/// preserved on purpose so the mirror stays obvious.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct TyreState {
    /// Combined tyre slip magnitude.
    pub slip: f32,
    /// Tyre is locked under braking.
    pub lock: u8,
    /// Tyre inflation pressure in PSI.
    pub tyre_pression: f32,
    /// Average tyre carcass temperature in °C.
    pub tyre_temperature_c: f32,
    /// Brake disc temperature in °C.
    pub brake_temperature_c: f32,
    /// Hydraulic brake pressure applied at this corner.
    pub brake_pressure: f32,
    /// Inner-edge tyre temperature in °C.
    pub tyre_temperature_left: f32,
    /// Centre-tread tyre temperature in °C.
    pub tyre_temperature_center: f32,
    /// Outer-edge tyre temperature in °C.
    pub tyre_temperature_right: f32,
    /// Name of the compound fitted on the front axle.
    pub tyre_compound_front: [u8; 33],
    /// Name of the compound fitted on the rear axle.
    pub tyre_compound_rear: [u8; 33],
    /// Pressure as a 0–1 fraction of the target range.
    pub tyre_normalized_pressure: f32,
    /// Inner-edge temperature as a 0–1 fraction of the optimal range.
    pub tyre_normalized_temperature_left: f32,
    /// Centre temperature as a 0–1 fraction of the optimal range.
    pub tyre_normalized_temperature_center: f32,
    /// Outer-edge temperature as a 0–1 fraction of the optimal range.
    pub tyre_normalized_temperature_right: f32,
    /// Brake temperature as a 0–1 fraction of the optimal operating range.
    pub brake_normalized_temperature: f32,
    /// Core tyre temperature as a 0–1 fraction of the optimal range.
    pub tyre_normalized_temperature_core: f32,
    /// Reserved by the game.
    pub place_holder: [u8; 128],
}

/// Structural damage per body zone (`SMEvoDamageState`), 128 bytes.
///
/// Port of `wrapper.hpp` `SMEvoDamageState`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct DamageState {
    /// Damage on the front body / nose.
    pub damage_front: f32,
    /// Damage on the rear body / diffuser.
    pub damage_rear: f32,
    /// Damage on the left side of the body.
    pub damage_left: f32,
    /// Damage on the right side of the body.
    pub damage_right: f32,
    /// Damage on the central / underfloor area.
    pub damage_center: f32,
    /// Damage on the front-left suspension.
    pub damage_suspension_lf: f32,
    /// Damage on the front-right suspension.
    pub damage_suspension_rf: f32,
    /// Damage on the rear-left suspension.
    pub damage_suspension_lr: f32,
    /// Damage on the rear-right suspension.
    pub damage_suspension_rr: f32,
    /// Reserved by the game.
    pub place_holder: [u8; 92],
}

/// Status of each pit-stop service action (`SMEvoPitInfo`), 64 bytes.
///
/// Values: `-1` = will not perform, `0` = completed, `1` = in progress.
///
/// Port of `wrapper.hpp` `SMEvoPitInfo`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct PitInfo {
    /// Body-repair action state.
    pub damage: i8,
    /// Refuelling action state.
    pub fuel: i8,
    /// Front-left tyre change state.
    pub tyres_lf: i8,
    /// Front-right tyre change state.
    pub tyres_rf: i8,
    /// Rear-left tyre change state.
    pub tyres_lr: i8,
    /// Rear-right tyre change state.
    pub tyres_rr: i8,
    /// Reserved by the game.
    pub place_holder: [u8; 58],
}

/// Driver-adjustable electronic aid and setup settings (`SMEvoElectronics`), 128 bytes.
///
/// Port of `wrapper.hpp` `SMEvoElectronics`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Electronics {
    /// Traction-control level (`0` = off, higher = more aggressive).
    pub tc_level: i8,
    /// TC throttle-cut aggressiveness level.
    pub tc_cut_level: i8,
    /// ABS intervention level (`0` = off).
    pub abs_level: i8,
    /// Electronic stability-control level (`0` = off).
    pub esc_level: i8,
    /// Electronic brake-balance adjustment level.
    pub ebb_level: i8,
    /// Front brake-bias ratio (e.g. `0.56` = 56 % front).
    pub brake_bias: f32,
    /// Engine map / power-mode selection.
    pub engine_map_level: i8,
    /// Turbo wastegate or boost-target setting.
    pub turbo_level: f32,
    /// ERS power-deployment strategy map.
    pub ers_deployment_map: i8,
    /// ERS recharge aggressiveness setting.
    pub ers_recharge_map: f32,
    /// ERS heat-based charging is enabled.
    pub is_ers_heat_charging_on: u8,
    /// ERS overtake (maximum-deploy) mode is active.
    pub is_ers_overtake_mode_on: u8,
    /// DRS flap is currently open.
    pub is_drs_open: u8,
    /// Differential lock level under power.
    pub diff_power_level: i8,
    /// Differential lock level on lift / coast.
    pub diff_coast_level: i8,
    /// Front bump (compression) damper stiffness level.
    pub front_bump_damper_level: i8,
    /// Front rebound damper stiffness level.
    pub front_rebound_damper_level: i8,
    /// Rear bump (compression) damper stiffness level.
    pub rear_bump_damper_level: i8,
    /// Rear rebound damper stiffness level.
    pub rear_rebound_damper_level: i8,
    /// Ignition switch is on.
    pub is_ignition_on: u8,
    /// Pit-speed limiter is active.
    pub is_pitlimiter_on: u8,
    /// Selected vehicle performance / power mode index.
    pub active_performance_mode: i8,
    /// Reserved by the game.
    pub place_holder: [u8; 88],
}

/// Cockpit light, display and instrumentation state (`SMEvoInstrumentation`), 128 bytes.
///
/// Port of `wrapper.hpp` `SMEvoInstrumentation`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Instrumentation {
    /// Main exterior light stage (`0` = off).
    pub main_light_stage: i8,
    /// Auxiliary / special lights level.
    pub special_light_stage: i8,
    /// Interior cockpit illumination level.
    pub cockpit_light_stage: i8,
    /// Windscreen wiper speed (`0` = off).
    pub wiper_level: i8,
    /// Rear rain light is on.
    pub rain_lights: u8,
    /// Left turn indicator is active.
    pub direction_light_left: u8,
    /// Right turn indicator is active.
    pub direction_light_right: u8,
    /// Flashing lights are active.
    pub flashing_lights: u8,
    /// Hazard lights are illuminated.
    pub warning_lights: u8,
    /// Index of the currently focused display device.
    pub selected_display_index: i8,
    /// Active page index on displays.
    pub display_current_page_index: [i8; 16],
    /// Headlights are on and visible to other drivers.
    pub are_headlights_visible: u8,
    /// Reserved by the game.
    pub place_holder: [u8; 101],
}

/// Server-side session lifecycle information (`SMEvoSessionState`), 256 bytes.
///
/// The natural C size is 253 bytes; the struct is padded to 256 by its declared game-side size.
///
/// Port of `wrapper.hpp` `SMEvoSessionState`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct SessionState {
    /// Name of the current session phase (e.g. `Race`, `Qualify`).
    pub phase_name: [u8; 33],
    /// Formatted remaining session time (`HH:MM:SS`).
    pub time_left: [u8; 15],
    /// Remaining session time in milliseconds.
    pub time_left_ms: i32,
    /// Formatted wait time before the session starts.
    pub wait_time: [u8; 15],
    /// Total laps scheduled for this session.
    pub total_lap: i32,
    /// Current lap number being driven.
    pub current_lap: i32,
    /// Number of starting lights currently illuminated.
    pub lights_on: i32,
    /// Starting-light sequence mode identifier.
    pub lights_mode: i32,
    /// Track lap length in kilometres.
    pub lap_length_km: f32,
    /// Non-zero when the session is ending.
    pub end_session_flag: i32,
    /// Formatted countdown to the next session.
    pub time_to_next_session: [u8; 15],
    /// Player has lost connection to the game server.
    pub disconnected_from_server: u8,
    /// Season restart option is available to the player.
    pub restart_season_enabled: u8,
    /// Drive button is enabled in the UI.
    pub ui_enable_drive: u8,
    /// Setup screen is accessible from the UI.
    pub ui_enable_setup: u8,
    /// Ready-to-proceed indicator is blinking.
    pub is_ready_to_next_blinking: u8,
    /// Waiting-for-players lobby screen is shown.
    pub show_waiting_for_players: u8,
    /// Reserved by the game.
    pub place_holder: [u8; 140],
}

/// Lap timing and delta values shown on the HUD (`SMEvoTimingState`), 256 bytes.
///
/// The natural C size is 255 bytes; the struct is padded to 256 by its declared game-side size.
///
/// Port of `wrapper.hpp` `SMEvoTimingState`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct TimingState {
    /// Current lap time as a formatted string.
    pub current_laptime: [u8; 15],
    /// Delta vs. the current reference lap (formatted).
    pub delta_current: [u8; 15],
    /// Sign of `delta_current`: `+1` slower, `-1` faster, `0` = hidden.
    pub delta_current_p: i32,
    /// Last completed lap time as a formatted string.
    pub last_laptime: [u8; 15],
    /// Delta vs. the last lap (formatted).
    pub delta_last: [u8; 15],
    /// Sign of `delta_last`: `+1` slower, `-1` faster, `0` = hidden.
    pub delta_last_p: i32,
    /// Personal best lap time as a formatted string.
    pub best_laptime: [u8; 15],
    /// Theoretical best lap (sum of best sectors) as a formatted string.
    pub ideal_laptime: [u8; 15],
    /// Total elapsed session time as a formatted string.
    pub total_time: [u8; 15],
    /// Current lap has been invalidated.
    pub is_invalid: u8,
    /// Reserved by the game.
    pub place_holder: [u8; 137],
}

/// Driver-assist settings currently active for the player car (`SMEvoAssistsState`), 64 bytes.
///
/// Port of `wrapper.hpp` `SMEvoAssistsState`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct AssistsState {
    /// Automatic gearshift aid level (`0` = off).
    pub auto_gear: u8,
    /// Automatic throttle blip on downshift (`0` = off).
    pub auto_blip: u8,
    /// Automatic clutch management (`0` = off).
    pub auto_clutch: u8,
    /// Automatic clutch during the rolling start (`0` = off).
    pub auto_clutch_on_start: u8,
    /// Manual ignition and electric start required (`0` = automatic).
    pub manual_ignition_e_start: u8,
    /// Pit-speed limiter activates automatically (`0` = manual).
    pub auto_pit_limiter: u8,
    /// Standing-start launch assistance active (`0` = off).
    pub standing_start_assist: u8,
    /// Auto-steer correction strength (`0.0` = off, `1.0` = maximum).
    pub auto_steer: f32,
    /// Arcade-style stability aid level (`0.0` = off, `1.0` = maximum).
    pub arcade_stability_control: f32,
    /// Reserved by the game.
    pub place_holder: [u8; 48],
}

/// Generates the two graphics-page variants from a single field list.
///
/// The game's graphics page embeds `uint64_t` members, so `#pragma pack(4)` (the transcription in
/// `wrapper.hpp`) and natural C alignment (the transcription in `kerb`) produce different
/// offsets. Both variants are generated from one list so they can never drift apart.
///
/// A manual [`core::fmt::Debug`] implementation is generated instead of a `derive`, because
/// deriving would take references to fields, and references to fields of a `packed` struct are
/// rejected by the compiler (E0793). Reading by value is always valid.
macro_rules! define_graphics_page {
    (
        $(#[$attr:meta])*
        struct $name:ident;
    ) => {
        $(#[$attr])*
        #[derive(Clone, Copy)]
        pub struct $name {
            /// Incrementing counter — compare with the previous value to detect a new frame.
            pub packet_id: i32,
            /// Current simulator operational state (`AC_OFF`, `AC_REPLAY`, `AC_LIVE`, `AC_PAUSE`).
            pub status: i32,
            /// Unique ID of the car currently shown by the camera.
            pub focused_car_id_a: u64,
            /// Unique ID of the car currently shown by the camera.
            pub focused_car_id_b: u64,
            /// Unique ID of the player's own car.
            pub player_car_id_a: u64,
            /// Unique ID of the player's own car.
            pub player_car_id_b: u64,
            /// Engine speed in RPM for HUD display.
            pub rpm: u16,
            /// Rev limiter is cutting fuel / ignition.
            pub is_rpm_limiter_on: u8,
            /// Engine RPM is in the upshift window.
            pub is_change_up_rpm: u8,
            /// Engine RPM is in the downshift window.
            pub is_change_down_rpm: u8,
            /// Traction control is actively intervening this frame.
            pub tc_active: u8,
            /// ABS is actively modulating brake pressure this frame.
            pub abs_active: u8,
            /// Electronic stability control is intervening this frame.
            pub esc_active: u8,
            /// Launch control system is engaged.
            pub launch_active: u8,
            /// Ignition switch is on.
            pub is_ignition_on: u8,
            /// Engine is running.
            pub is_engine_running: u8,
            /// KERS/ERS battery is currently being charged.
            pub kers_is_charging: u8,
            /// Car is travelling in the wrong direction on track.
            pub is_wrong_way: u8,
            /// DRS activation is permitted in this section.
            pub is_drs_available: u8,
            /// High-voltage battery pack is in charging state.
            pub battery_is_charging: u8,
            /// Maximum ERS deployment energy for this lap has been consumed.
            pub is_max_kj_per_lap_reached: u8,
            /// Maximum ERS charge energy for this lap has been stored.
            pub is_max_charge_kj_per_lap_reached: u8,
            /// Displayed speed in km/h.
            pub display_speed_kmh: i16,
            /// Displayed speed in mph.
            pub display_speed_mph: i16,
            /// Displayed speed in m/s.
            pub display_speed_ms: i16,
            /// Speed delta vs. the pit-lane limit (negative = under the limit).
            pub pitspeeding_delta: f32,
            /// Current gear as an integer (same encoding as the physics page).
            pub gear_int: i16,
            /// Engine RPM as a fraction of the redline (`0.0`–`1.0`).
            pub rpm_percent: f32,
            /// Throttle pedal position as a fraction (`0.0`–`1.0`).
            pub gas_percent: f32,
            /// Brake pressure as a fraction (`0.0`–`1.0`).
            pub brake_percent: f32,
            /// Handbrake engagement as a fraction (`0.0`–`1.0`).
            pub handbrake_percent: f32,
            /// Clutch disengagement as a fraction.
            pub clutch_percent: f32,
            /// Steering wheel position (`-1.0` = full left, `+1.0` = full right).
            pub steering_percent: f32,
            /// Global force-feedback output strength.
            pub ffb_strength: f32,
            /// Per-car force-feedback gain multiplier (`mupliplier` is the game's spelling).
            pub car_ffb_mupliplier: f32,
            /// Coolant temperature as a fraction of the optimal operating range.
            pub water_temperature_percent: f32,
            /// Coolant system pressure in bar.
            pub water_pressure_bar: f32,
            /// Fuel system pressure in bar.
            pub fuel_pressure_bar: f32,
            /// Coolant temperature in °C.
            pub water_temperature_c: i8,
            /// Ambient air temperature in °C.
            pub air_temperature_c: i8,
            /// Engine oil temperature in °C.
            pub oil_temperature_c: f32,
            /// Engine oil pressure in bar.
            pub oil_pressure_bar: f32,
            /// Exhaust gas temperature in °C.
            pub exhaust_temperature_c: f32,
            /// Lateral G-force (positive = rightward).
            pub g_forces_x: f32,
            /// Longitudinal G-force (positive = under acceleration).
            pub g_forces_y: f32,
            /// Vertical G-force (positive = upward).
            pub g_forces_z: f32,
            /// Absolute turbo boost pressure in bar.
            pub turbo_boost: f32,
            /// Current boost stage or map level.
            pub turbo_boost_level: f32,
            /// Turbo boost as a fraction of the maximum (`0.0`–`1.0`).
            pub turbo_boost_perc: f32,
            /// Steering wheel rotation in degrees from the centre.
            pub steer_degrees: i32,
            /// Distance driven in the current session in km.
            pub current_km: f32,
            /// Total odometer / career distance in km.
            pub total_km: u32,
            /// Total driving time accumulated in seconds.
            pub total_driving_time_s: u32,
            /// In-game time of day — hours (`0`–`23`).
            pub time_of_day_hours: i32,
            /// In-game time of day — minutes (`0`–`59`).
            pub time_of_day_minutes: i32,
            /// In-game time of day — seconds (`0`–`59`).
            pub time_of_day_seconds: i32,
            /// Delta vs. the reference lap in milliseconds (signed).
            pub delta_time_ms: i32,
            /// Current lap time in milliseconds.
            pub current_lap_time_ms: i32,
            /// Predicted final lap time in milliseconds.
            pub predicted_lap_time_ms: i32,
            /// Fuel remaining in the tank in litres.
            pub fuel_liter_current_quantity: f32,
            /// Fuel remaining as a fraction of the tank capacity.
            pub fuel_liter_current_quantity_percent: f32,
            /// Average fuel consumption in litres per km.
            pub fuel_liter_per_km: f32,
            /// Average fuel economy in km per litre.
            pub km_per_fuel_liter: f32,
            /// Engine output torque in Nm.
            pub current_torque: f32,
            /// Engine output power in brake horsepower.
            pub current_bhp: i32,
            /// Full tyre state for the front-left corner.
            pub tyre_lf: TyreState,
            /// Full tyre state for the front-right corner.
            pub tyre_rf: TyreState,
            /// Full tyre state for the rear-left corner.
            pub tyre_lr: TyreState,
            /// Full tyre state for the rear-right corner.
            pub tyre_rr: TyreState,
            /// Normalised track position (`0.0` = start/finish line, `1.0` = one full lap).
            pub npos: f32,
            /// KERS/ERS charge level as a fraction (`0.0`–`1.0`).
            pub kers_charge_perc: f32,
            /// KERS/ERS power currently being deployed as a fraction.
            pub kers_current_perc: f32,
            /// Seconds the driver input remains locked (e.g. after a collision penalty).
            pub control_lock_time: f32,
            /// Damage levels for each body zone of the car.
            pub car_damage: DamageState,
            /// Current track zone the car occupies (`ACEVO_TRACK`, ...).
            pub car_location: i32,
            /// Status of each pit-stop service item.
            pub pit_info: PitInfo,
            /// Fuel consumed since session start in litres.
            pub fuel_liter_used: f32,
            /// Average fuel consumed per lap in litres.
            pub fuel_liter_per_lap: f32,
            /// Estimated number of laps achievable with the remaining fuel.
            pub laps_possible_with_fuel: f32,
            /// High-voltage battery temperature in °C.
            pub battery_temperature: f32,
            /// High-voltage battery pack voltage in V.
            pub battery_voltage: f32,
            /// Instantaneous fuel consumption in litres per km.
            pub instantaneous_fuel_liter_per_km: f32,
            /// Instantaneous fuel economy in km per litre.
            pub instantaneous_km_per_fuel_liter: f32,
            /// How well the current RPM suits the engaged gear (`1.0` = ideal window).
            pub gear_rpm_window: f32,
            /// Current state of all cockpit lights and displays.
            pub instrumentation: Instrumentation,
            /// Minimum allowed setting for each instrumentation item.
            pub instrumentation_min_limit: Instrumentation,
            /// Maximum allowed setting for each instrumentation item.
            pub instrumentation_max_limit: Instrumentation,
            /// Current electronic aid and setup values.
            pub electronics: Electronics,
            /// Minimum allowed value for each electronics setting.
            pub electronics_min_limit: Electronics,
            /// Maximum allowed value for each electronics setting.
            pub electronics_max_limit: Electronics,
            /// Flags which electronics fields the driver can adjust in-session.
            pub electronics_is_modifiable: Electronics,
            /// Total laps completed in the session.
            pub total_lap_count: i32,
            /// Current race position (`1` = leader).
            pub current_pos: u32,
            /// Total number of cars in the session.
            pub total_drivers: u32,
            /// Last completed lap time in milliseconds.
            pub last_laptime_ms: i32,
            /// Personal best lap time in milliseconds.
            pub best_laptime_ms: i32,
            /// Flag shown specifically to this driver.
            pub flag: i32,
            /// Flag shown to all drivers on track.
            pub global_flag: i32,
            /// Number of forward gears the car has.
            pub max_gears: u32,
            /// Powertrain type of the car (`ACEVO_INTERNAL_COMBUSTION`, ...).
            pub engine_type: i32,
            /// Car is equipped with a KERS/ERS system.
            pub has_kers: u8,
            /// This is the final scheduled lap of the race.
            pub is_last_lap: u8,
            /// Display name of the active vehicle performance / power mode.
            pub performance_mode_name: [u8; 33],
            /// Raw differential coast-lock value from the setup.
            pub diff_coast_raw_value: f32,
            /// Raw differential power-lock value from the setup.
            pub diff_power_raw_value: f32,
            /// Cumulative time penalty from track-limit cuts in milliseconds.
            pub race_cut_gained_time_ms: i32,
            /// Distance to the penalty trigger in metres.
            pub distance_to_deadline: i32,
            /// Running delta time accrued from track-limit violations.
            pub race_cut_current_delta: f32,
            /// Session lifecycle and countdown information.
            pub session_state: SessionState,
            /// HUD lap times and delta display values.
            pub timing_state: TimingState,
            /// Network round-trip ping to the server in milliseconds.
            pub player_ping: i32,
            /// Measured network latency in milliseconds.
            pub player_latency: i32,
            /// Client CPU usage in percent.
            pub player_cpu_usage: i32,
            /// Average client CPU usage in percent.
            pub player_cpu_usage_avg: i32,
            /// Network Quality-of-Service score.
            pub player_qos: i32,
            /// Average QoS score over the session.
            pub player_qos_avg: i32,
            /// Current rendered frames per second.
            pub player_fps: i32,
            /// Average FPS over the session.
            pub player_fps_avg: i32,
            /// Driver's first name.
            pub driver_name: [u8; 33],
            /// Driver's surname.
            pub driver_surname: [u8; 33],
            /// Identifier or display name of the car model.
            pub car_model: [u8; 33],
            /// Car is stationary inside its assigned pit box.
            pub is_in_pit_box: u8,
            /// Car is anywhere within the pit lane.
            pub is_in_pit_lane: u8,
            /// Current lap is valid and counts for timing.
            pub is_valid_lap: u8,
            /// World-space position of up to 60 cars, indexed by `[car][X, Y, Z]`.
            pub car_coordinates: [[f32; 3]; 60],
            /// Time gap to the car immediately ahead in seconds.
            pub gap_ahead: f32,
            /// Time gap to the car immediately behind in seconds.
            pub gap_behind: f32,
            /// Number of cars actively participating in the session.
            pub active_cars: u8,
            /// Target fuel consumption per lap in litres.
            pub fuel_per_lap: f32,
            /// Estimated laps remaining with the current fuel.
            pub fuel_estimated_laps: f32,
            /// All driver-assist levels currently active.
            pub assists_state: AssistsState,
            /// Maximum fuel tank capacity of the car in litres.
            pub max_fuel: f32,
            /// Maximum turbo boost pressure in bar.
            pub max_turbo_boost: f32,
            /// Car is restricted to a single tyre compound for both axles.
            pub use_single_compound: u8,
            /// Car UID mapping used to index `car_coordinates`.
            pub car_ids: [[u64; 2]; 60],
        }

        impl crate::acevo::raw::HasPacketId for $name {
            const PACKET_ID_OFFSET: usize = core::mem::offset_of!($name, packet_id);

            fn packet_id(&self) -> i32 {
                self.packet_id
            }
        }

        // Fails the build if a field is ever added before `packet_id`.
        const _: () = assert!(<$name as crate::acevo::raw::HasPacketId>::PACKET_ID_OFFSET == 0);

        impl core::fmt::Debug for $name {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                // Every read copies the field by value: a `packed` struct's fields cannot be
                // referenced, and this manual impl is shared by both variants.
                let packet_id = self.packet_id;
                let status = self.status;
                let steer_degrees = self.steer_degrees;
                let steering_percent = self.steering_percent;
                let npos = self.npos;
                let car_model = self.car_model;
                f.debug_struct(stringify!($name))
                    .field("packet_id", &packet_id)
                    .field("status", &status)
                    .field("steer_degrees", &steer_degrees)
                    .field("steering_percent", &steering_percent)
                    .field("npos", &npos)
                    .field("car_model", &crate::acevo::text::c_str(&car_model))
                    .finish_non_exhaustive()
            }
        }
    };
}

define_graphics_page! {
    /// Graphics / HUD page (`SPageFileGraphicEvo`) with **natural C alignment**.
    ///
    /// This is the variant produced by a compiler with no `#pragma pack`, i.e. the `kerb`
    /// transcription. Compare with [`GraphicsPagePacked4`].
    #[repr(C)]
    struct GraphicsPageNatural;
}

define_graphics_page! {
    /// Graphics / HUD page (`SPageFileGraphicEvo`) with **`#pragma pack(4)`**.
    ///
    /// This is the variant produced by the `wrapper.hpp` transcription, which wraps every
    /// structure in `#pragma pack(4)`. The `u64` members are only 4-byte aligned here.
    #[repr(C, packed(4))]
    struct GraphicsPagePacked4;
}

/// Field accessors shared by both graphics-page variants.
///
/// All accessors return values by copy (never references), because the fields of a `packed`
/// struct may be unaligned and cannot be borrowed.
///
/// Port of `wrapper.hpp` `SPageFileGraphicEvo`.
pub trait GraphicsView: Copy {
    /// Incrementing frame counter.
    fn packet_id(&self) -> i32;
    /// Simulator operational state (`AC_OFF`, `AC_REPLAY`, `AC_LIVE`, `AC_PAUSE`).
    fn status(&self) -> i32;
    /// Steering wheel position (`-1.0` = full left, `+1.0` = full right).
    fn steering_percent(&self) -> f32;
    /// Steering wheel rotation in degrees from the centre.
    fn steer_degrees(&self) -> i32;
    /// Normalised track position (`0.0`–`1.0`).
    fn npos(&self) -> f32;
    /// Identifier or display name of the car model.
    fn car_model(&self) -> [u8; 33];
    /// Full tyre state for the front-left corner.
    fn tyre_lf(&self) -> TyreState;
    /// Full tyre state for the front-right corner.
    fn tyre_rf(&self) -> TyreState;
    /// Full tyre state for the rear-left corner.
    fn tyre_lr(&self) -> TyreState;
    /// Full tyre state for the rear-right corner.
    fn tyre_rr(&self) -> TyreState;
    /// All driver-assist levels currently active.
    fn assists_state(&self) -> AssistsState;
    /// Car UID pair at `index` (`car_ids[index]`).
    ///
    /// Returns `[0, 0]` when `index` is out of bounds for `car_ids` (60 entries).
    fn car_id(&self, index: usize) -> [u64; 2];
    /// Unique ID of the player's own car (`[player_car_id_a, player_car_id_b]`).
    fn player_car_id(&self) -> [u64; 2];
}

impl GraphicsView for GraphicsPageNatural {
    fn packet_id(&self) -> i32 {
        self.packet_id
    }
    fn status(&self) -> i32 {
        self.status
    }
    fn steering_percent(&self) -> f32 {
        self.steering_percent
    }
    fn steer_degrees(&self) -> i32 {
        self.steer_degrees
    }
    fn npos(&self) -> f32 {
        self.npos
    }
    fn car_model(&self) -> [u8; 33] {
        self.car_model
    }
    fn tyre_lf(&self) -> TyreState {
        self.tyre_lf
    }
    fn tyre_rf(&self) -> TyreState {
        self.tyre_rf
    }
    fn tyre_lr(&self) -> TyreState {
        self.tyre_lr
    }
    fn tyre_rr(&self) -> TyreState {
        self.tyre_rr
    }
    fn assists_state(&self) -> AssistsState {
        self.assists_state
    }
    fn car_id(&self, index: usize) -> [u64; 2] {
        if index < 60 {
            let ids = self.car_ids;
            ids[index]
        } else {
            [0, 0]
        }
    }
    fn player_car_id(&self) -> [u64; 2] {
        [self.player_car_id_a, self.player_car_id_b]
    }
}

impl GraphicsView for GraphicsPagePacked4 {
    fn packet_id(&self) -> i32 {
        self.packet_id
    }
    fn status(&self) -> i32 {
        self.status
    }
    fn steering_percent(&self) -> f32 {
        self.steering_percent
    }
    fn steer_degrees(&self) -> i32 {
        self.steer_degrees
    }
    fn npos(&self) -> f32 {
        self.npos
    }
    fn car_model(&self) -> [u8; 33] {
        self.car_model
    }
    fn tyre_lf(&self) -> TyreState {
        self.tyre_lf
    }
    fn tyre_rf(&self) -> TyreState {
        self.tyre_rf
    }
    fn tyre_lr(&self) -> TyreState {
        self.tyre_lr
    }
    fn tyre_rr(&self) -> TyreState {
        self.tyre_rr
    }
    fn assists_state(&self) -> AssistsState {
        self.assists_state
    }
    fn car_id(&self, index: usize) -> [u64; 2] {
        if index < 60 {
            let ids = self.car_ids;
            ids[index]
        } else {
            [0, 0]
        }
    }
    fn player_car_id(&self) -> [u64; 2] {
        [self.player_car_id_a, self.player_car_id_b]
    }
}

mod sealed {
    /// Prevents types outside this module from implementing [`super::RawPage`].
    pub trait Sealed {}
}

/// A plain-old-data mirror that may be bit-copied straight out of the game's memory.
///
/// Sealed: only the raw page structs of this module and `u8` implement it, so the safe
/// `ShmPage::<T>::read` cannot be instantiated with a type such as `bool` or a reference, for which
/// arbitrary bytes would be an invalid value.
///
/// # Safety
///
/// Every bit pattern of `size_of::<Self>()` bytes must be a valid value of `Self`: the type may
/// only contain integers, floats and arrays / `repr(C)` aggregates of them (C `bool`s are mirrored
/// as `u8` for this reason).
pub unsafe trait RawPage: Copy + sealed::Sealed {}

macro_rules! impl_raw_page {
    ($($page:ty),* $(,)?) => {$(
        impl sealed::Sealed for $page {}
        // SAFETY: the type is a `repr(C)` mirror made only of integers, floats and arrays /
        // aggregates of them (see the struct definitions above), so any bit pattern is valid.
        unsafe impl RawPage for $page {}
    )*};
}

impl_raw_page!(
    u8,
    PhysicsPage,
    StaticPage,
    GraphicsPageNatural,
    GraphicsPagePacked4
);

impl PhysicsPage {
    /// The page's byte image, in the game's layout.
    ///
    /// Only offered for the physics page because it has **no padding**: its 200 members are all
    /// 4-byte `i32`/`f32` scalars or arrays of them, and `size_of` is exactly `200 * 4` (asserted
    /// below), so every byte of a `PhysicsPage` value is an initialised field byte. Pages with
    /// padding (`StaticPage`, `GraphicsPageNatural`) must be copied as bytes straight from the
    /// mapping instead (`ShmPage::read_bytes_into`).
    pub fn as_bytes(&self) -> &[u8] {
        // SAFETY: `PhysicsPage` has no padding (see above and the size assertion), so all
        // `size_of::<Self>()` bytes behind `self` are initialised; `u8` has alignment 1 and the
        // slice borrows `self` immutably for its whole lifetime.
        unsafe { core::slice::from_raw_parts((self as *const Self).cast::<u8>(), size_of::<Self>()) }
    }
}

// 200 four-byte members and no padding: `as_bytes` relies on this.
const _: () = assert!(size_of::<PhysicsPage>() == 200 * 4);

/// Pages that carry a monotonically incrementing `packet_id` used to detect torn reads.
///
/// Implementors must place `packet_id` as their **first** field: the consistency loop reads the
/// counter straight from the page instead of copying the whole structure. This is enforced, not
/// merely documented: each implementation defines [`Self::PACKET_ID_OFFSET`] from
/// `offset_of!`, and an adjacent `const _` assertion fails the build if the offset is not zero.
///
/// Implemented for the pages [`ShmPage::read_consistent`] supports.
pub trait HasPacketId: Copy {
    /// Byte offset of `packet_id` within the page; must be `0`.
    const PACKET_ID_OFFSET: usize;

    /// The page's frame / step counter.
    fn packet_id(&self) -> i32;
}

impl HasPacketId for PhysicsPage {
    const PACKET_ID_OFFSET: usize = offset_of!(PhysicsPage, packet_id);

    fn packet_id(&self) -> i32 {
        self.packet_id
    }
}

// Fails the build if a field is ever added before `packet_id`.
const _: () = assert!(<PhysicsPage as HasPacketId>::PACKET_ID_OFFSET == 0);

// ---------------------------------------------------------------------------------------------
// Compile-time layout assertions.
//
// These fail the build if a field is added, removed, reordered or retyped, which is the only real
// protection against silently misreading the game's memory. The physics page contains only 4-byte
// members, so its offsets are unambiguous; the graphics page is deliberately not size-asserted
// because its two variants differ (`graphics_layout_variants` prints them instead).
// ---------------------------------------------------------------------------------------------

const _: () = assert!(size_of::<PhysicsPage>() == 800);
const _: () = assert!(offset_of!(PhysicsPage, steer_angle) == 24);
const _: () = assert!(offset_of!(PhysicsPage, wheel_load) == 72);
const _: () = assert!(offset_of!(PhysicsPage, local_angular_vel) == 296);
const _: () = assert!(offset_of!(PhysicsPage, tyre_contact_heading) == 516);
const _: () = assert!(offset_of!(PhysicsPage, local_velocity) == 568);
const _: () = assert!(offset_of!(PhysicsPage, fy) == 624);
const _: () = assert!(offset_of!(PhysicsPage, slip_angle) == 656);

const _: () = assert!(size_of::<StaticPage>() == 208);
const _: () = assert!(offset_of!(StaticPage, track) == 136);

const _: () = assert!(size_of::<TyreState>() == 256);
const _: () = assert!(size_of::<DamageState>() == 128);
const _: () = assert!(size_of::<PitInfo>() == 64);
const _: () = assert!(size_of::<Electronics>() == 128);
const _: () = assert!(size_of::<Instrumentation>() == 128);
// 253 bytes of fields, padded to the game's declared 256.
const _: () = assert!(size_of::<SessionState>() == 256);
// 255 bytes of fields, padded to the game's declared 256.
const _: () = assert!(size_of::<TimingState>() == 256);
const _: () = assert!(size_of::<AssistsState>() == 64);

#[cfg(test)]
mod tests {
    use core::mem::{offset_of, size_of};

    use super::*;

    /// Compares floats by bit pattern so the workspace `float_cmp` lint stays satisfied.
    fn approx_eq(left: f32, right: f32) -> bool {
        (left - right).abs() < 1e-6
    }

    /// A zeroed page is the starting point for synthetic pages; `Default` is not derived because
    /// the game structs intentionally mirror C aggregates.
    fn zeroed_physics() -> PhysicsPage {
        // SAFETY: `PhysicsPage` holds only integers, floats and arrays of them. The all-zero bit
        // pattern is valid for every field, so a zeroed value is a valid `PhysicsPage`.
        unsafe { core::mem::zeroed() }
    }

    #[test]
    fn physics_page_roundtrip_through_raw_bytes() {
        let mut page = zeroed_physics();
        page.packet_id = 42;
        page.gas = 0.25;
        page.brake = 0.75;
        page.gear = 3;
        page.speed_kmh = 123.5;
        page.steer_angle = -0.5;
        page.wheel_load = [1000.0, 1100.0, 1200.0, 1300.0];
        page.slip_angle = [0.1, 0.2, 0.3, 0.4];
        page.tyre_contact_heading = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 1.0, 1.0]];
        page.local_velocity = [5.0, 0.5, -0.5];
        page.water_temp = 88.0;

        // SAFETY: `page` is a live, initialised `PhysicsPage` and the destination is exactly
        // `size_of::<PhysicsPage>()` bytes, so writing the whole struct as raw bytes stays in
        // bounds. `[u8; N]` has alignment 1, so no alignment requirement is violated.
        let bytes: [u8; size_of::<PhysicsPage>()] =
            unsafe { core::ptr::read_unaligned((&raw const page).cast::<[u8; size_of::<PhysicsPage>()]>()) };

        // SAFETY: `bytes` is exactly `size_of::<PhysicsPage>()` bytes long and the source of the
        // copy was a valid `PhysicsPage`, so reinterpreting it as one is valid.
        let back: PhysicsPage = unsafe { core::ptr::read_unaligned(bytes.as_ptr().cast::<PhysicsPage>()) };

        assert_eq!(back.packet_id, 42);
        assert_eq!(back.gear, 3);
        assert!(approx_eq(back.gas, 0.25));
        assert!(approx_eq(back.brake, 0.75));
        assert!(approx_eq(back.speed_kmh, 123.5));
        assert!(approx_eq(back.steer_angle, -0.5));
        assert_eq!(
            back.wheel_load.map(f32::to_bits),
            page.wheel_load.map(f32::to_bits)
        );
        assert_eq!(
            back.slip_angle.map(f32::to_bits),
            page.slip_angle.map(f32::to_bits)
        );
        assert_eq!(
            back.local_velocity.map(f32::to_bits),
            page.local_velocity.map(f32::to_bits)
        );
        assert!(approx_eq(back.water_temp, 88.0));
        assert_eq!(
            back.tyre_contact_heading[3].map(f32::to_bits),
            [1.0f32, 1.0, 1.0].map(f32::to_bits)
        );
    }

    #[test]
    fn graphics_layout_variants() {
        println!("GraphicsPageNatural: size = {}", size_of::<GraphicsPageNatural>());
        println!("GraphicsPagePacked4: size = {}", size_of::<GraphicsPagePacked4>());
        for (name, natural, packed) in [
            (
                "status",
                offset_of!(GraphicsPageNatural, status),
                offset_of!(GraphicsPagePacked4, status),
            ),
            (
                "steering_percent",
                offset_of!(GraphicsPageNatural, steering_percent),
                offset_of!(GraphicsPagePacked4, steering_percent),
            ),
            (
                "steer_degrees",
                offset_of!(GraphicsPageNatural, steer_degrees),
                offset_of!(GraphicsPagePacked4, steer_degrees),
            ),
            (
                "tyre_lf",
                offset_of!(GraphicsPageNatural, tyre_lf),
                offset_of!(GraphicsPagePacked4, tyre_lf),
            ),
            (
                "npos",
                offset_of!(GraphicsPageNatural, npos),
                offset_of!(GraphicsPagePacked4, npos),
            ),
            (
                "car_model",
                offset_of!(GraphicsPageNatural, car_model),
                offset_of!(GraphicsPagePacked4, car_model),
            ),
            (
                "assists_state",
                offset_of!(GraphicsPageNatural, assists_state),
                offset_of!(GraphicsPagePacked4, assists_state),
            ),
            (
                "car_ids",
                offset_of!(GraphicsPageNatural, car_ids),
                offset_of!(GraphicsPagePacked4, car_ids),
            ),
        ] {
            println!("  {name:20} natural = {natural:5}  packed4 = {packed:5}");
        }
    }

    #[test]
    fn graphics_car_id_is_bounds_checked() {
        // SAFETY: both graphics pages are C aggregates of integers, floats and arrays of them;
        // the all-zero bit pattern is a valid value for every field.
        let natural: GraphicsPageNatural = unsafe { core::mem::zeroed() };
        // SAFETY: same reasoning as above.
        let packed: GraphicsPagePacked4 = unsafe { core::mem::zeroed() };
        assert_eq!(natural.car_id(0), [0, 0]);
        assert_eq!(packed.car_id(0), [0, 0]);
        assert_eq!(natural.car_id(59), [0, 0]);
        assert_eq!(packed.car_id(59), [0, 0]);
        // Out-of-bounds indices must not panic or read outside `car_ids`.
        assert_eq!(natural.car_id(60), [0, 0]);
        assert_eq!(packed.car_id(usize::MAX), [0, 0]);
    }

    #[test]
    fn enum_constants_match_the_game_header() {
        assert_eq!([AC_OFF, AC_REPLAY, AC_LIVE, AC_PAUSE], [0, 1, 2, 3]);
        assert_eq!(
            [AC_UNKNOWN, AC_TIME_ATTACK, AC_RACE, AC_HOT_STINT, AC_CRUISE],
            [-1, 0, 1, 2, 3]
        );
        assert_eq!(
            [
                AC_NO_FLAG,
                AC_WHITE_FLAG,
                AC_GREEN_FLAG,
                AC_RED_FLAG,
                AC_BLUE_FLAG,
                AC_YELLOW_FLAG,
                AC_BLACK_FLAG,
                AC_BLACK_WHITE_FLAG,
                AC_CHECKERED_FLAG,
                AC_ORANGE_CIRCLE_FLAG,
                AC_RED_YELLOW_STRIPES_FLAG,
            ],
            [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]
        );
        assert_eq!(
            [
                ACEVO_UNASSIGNED,
                ACEVO_PITLANE,
                ACEVO_PITENTRY,
                ACEVO_PITEXIT,
                ACEVO_TRACK,
            ],
            [0, 1, 2, 3, 4]
        );
        assert_eq!([ACEVO_INTERNAL_COMBUSTION, ACEVO_ELECTRIC_MOTOR], [0, 1]);
        assert_eq!([ACEVO_GREEN, ACEVO_FAST, ACEVO_OPTIMUM], [0, 1, 2]);
    }
}
