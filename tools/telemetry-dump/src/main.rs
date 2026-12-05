//! Diagnostic CLI for the AC EVO shared-memory pages (task 003).
//!
//! Four subcommands:
//!
//! * `info` — static session metadata plus `status`/`car_model` of both graphics layouts.
//! * `layout` — scores the natural and `packed(4)` graphics layouts to decide which one the game
//!   really publishes.
//! * `live` — non-scrolling terminal panel at ~10 Hz (crossterm, Ctrl+C restores the terminal).
//! * `record` — writes a `.wjrec` file from the `wheeljoy-telemetry` recording format.
//!
//! All subcommands survive a closed game: they print a friendly message and (for `live`/`record`)
//! retry opening the mappings every second. Once open, a closed or paused game is detected by the
//! `packet_id` counters no longer changing (see [`StallMonitor`]); re-opening the mapping cannot be
//! used for that, because this process's own handles keep the named mappings alive.

mod estimate;

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use clap::{Parser, Subcommand, ValueEnum};

use wheeljoy_telemetry::acevo::shm::{AcEvoShm, ShmError};
use wheeljoy_telemetry::acevo::text::c_str;
use wheeljoy_telemetry::acevo::{
    GraphicsPageNatural, GraphicsPagePacked4, GraphicsView, PhysicsPage, TyreState,
};
use wheeljoy_telemetry::recording::RecordingWriter;

/// Message printed whenever the game is closed or still in the setup screen.
const NOT_RUNNING_MSG: &str = concat!(
    "AC EVO não está rodando ou não está em sessão ",
    "(a shared memory fica desativada com a tela de setup aberta)"
);

/// Sampling period of the `live`/`record` loops (~1 kHz).
const SAMPLE_PERIOD: Duration = Duration::from_millis(1);

/// Front saturation is estimated from `|fy| / wheel_load`; below this load the ratio is noise.
const MIN_LOAD_FOR_SATURATION_N: f32 = 1.0;

#[derive(Parser, Debug)]
#[command(
    name = "telemetry-dump",
    version = env!("CARGO_PKG_VERSION"),
    about = "Inspect and record the AC EVO shared-memory pages"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Print static session metadata and the graphics status for both layouts.
    Info,
    /// Score the natural and packed(4) graphics layouts.
    Layout,
    /// Live non-scrolling panel (Ctrl+C to exit).
    Live {
        /// Graphics layout to read.
        #[arg(long, value_enum, default_value_t = GraphicsLayout::Natural)]
        graphics_layout: GraphicsLayout,
        /// Panel refresh rate in Hz.
        #[arg(long, value_parser = clap::value_parser!(u32).range(1..=60), default_value_t = 10)]
        hz: u32,
    },
    /// Record the shared memory into a `.wjrec` file (Ctrl+C to stop).
    Record {
        /// Destination file.
        file: PathBuf,
        /// Stop after this many seconds instead of waiting for Ctrl+C.
        #[arg(long)]
        duration: Option<f64>,
        /// Graphics layout to record.
        #[arg(long, value_enum, default_value_t = GraphicsLayout::Natural)]
        graphics_layout: GraphicsLayout,
    },
}

/// Graphics-page layout the user asked to read.
#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
enum GraphicsLayout {
    /// Natural C alignment (the `kerb` transcription).
    Natural,
    /// `#pragma pack(4)` (the `wrapper.hpp` transcription).
    Packed4,
}

impl std::fmt::Display for GraphicsLayout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Natural => f.write_str("natural"),
            Self::Packed4 => f.write_str("packed4"),
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // `{error:#}` prints the anyhow context chain without a backtrace.
            eprintln!("erro: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<()> {
    match cli.command {
        Command::Info => cmd_info(),
        Command::Layout => cmd_layout(),
        Command::Live { graphics_layout, hz } => cmd_live(graphics_layout, hz),
        Command::Record {
            file,
            duration,
            graphics_layout,
        } => cmd_record(&file, duration, graphics_layout),
    }
}

// ---------------------------------------------------------------------------------------------
// Shared helpers.
// ---------------------------------------------------------------------------------------------

/// Installs the Ctrl+C handler and returns the flag it sets.
fn install_stop_flag() -> Result<Arc<AtomicBool>> {
    let stop = Arc::new(AtomicBool::new(false));
    let handler_flag = Arc::clone(&stop);
    ctrlc::set_handler(move || handler_flag.store(true, Ordering::Relaxed))
        .context("installing the Ctrl+C handler")?;
    Ok(stop)
}

/// Converts a `--duration` value into a `Duration`, rejecting nonsense.
fn parse_duration(seconds: Option<f64>) -> Result<Option<Duration>> {
    match seconds {
        None => Ok(None),
        Some(secs) => {
            if !secs.is_finite() || secs <= 0.0 {
                anyhow::bail!("--duration must be a positive, finite number of seconds");
            }
            Ok(Some(
                Duration::try_from_secs_f64(secs).context("--duration is out of range")?,
            ))
        }
    }
}

/// Waits `duration` in small slices, returning `true` as soon as Ctrl+C or the deadline fires.
fn interrupted(stop: &AtomicBool, duration: Duration, deadline: Option<Instant>) -> bool {
    let end = Instant::now() + duration;
    while Instant::now() < end {
        if stop.load(Ordering::Relaxed) {
            return true;
        }
        if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    stop.load(Ordering::Relaxed) || deadline.is_some_and(|deadline| Instant::now() >= deadline)
}

/// Opens the mappings, retrying every second while the game is closed.
///
/// Returns `Ok(None)` when Ctrl+C or the `--duration` deadline fires before the game is ready.
fn open_or_wait(stop: &AtomicBool, deadline: Option<Instant>) -> Result<Option<AcEvoShm>> {
    loop {
        match AcEvoShm::open() {
            Ok(shm) => return Ok(Some(shm)),
            Err(ShmError::NotRunning) => {
                println!("{NOT_RUNNING_MSG}");
                // Only hint at a retry when `--duration` leaves time for another attempt.
                let can_retry =
                    deadline.is_none_or(|deadline| Instant::now() + Duration::from_secs(1) < deadline);
                if can_retry {
                    println!("tentando de novo em 1 s (Ctrl+C para sair)...");
                }
                if interrupted(stop, Duration::from_secs(1), deadline) {
                    return Ok(None);
                }
            }
            Err(error) => return Err(error).context("opening the AC EVO shared memory"),
        }
    }
}

/// Fractional seconds since `start` as nanoseconds, saturating at `u64::MAX`.
fn nanos_since(start: Instant) -> u64 {
    u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX)
}

/// Wall-clock milliseconds since the Unix epoch.
fn unix_ms_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

/// Sleeps until `deadline`.
///
/// Windows' default timer resolution is coarse (~15.6 ms without `timeBeginPeriod`), so a plain
/// `thread::sleep` of 1 ms can overshoot badly. `timeBeginPeriod(1)` would need the `winmm`
/// feature of `windows-sys`, which is not in this tool's allowed dependency list, so the loop
/// sleeps up to a short spin window before the deadline and spins on `Instant` for the rest:
/// ~1 kHz sampling with a bounded, small CPU cost (at most ~30 % of a core on the spin window,
/// nothing else runs in it). Measured on this machine: ~1010 µs median interval with a 300 µs
/// spin window.
fn sleep_until(deadline: Instant) {
    let now = Instant::now();
    if deadline <= now {
        return;
    }
    // Never spend more than half of the remaining time spinning.
    const SPIN_WINDOW: Duration = Duration::from_micros(300);
    let spin = SPIN_WINDOW.min(deadline.saturating_duration_since(now) / 2);
    if let Some(pre_sleep_target) = deadline.checked_sub(spin)
        && pre_sleep_target > now
    {
        std::thread::sleep(pre_sleep_target - now);
    }
    while Instant::now() < deadline {
        std::hint::spin_loop();
    }
}

// ---------------------------------------------------------------------------------------------
// `info`.
// ---------------------------------------------------------------------------------------------

fn cmd_info() -> Result<()> {
    let shm = match AcEvoShm::open() {
        Ok(shm) => shm,
        Err(ShmError::NotRunning) => {
            println!("{NOT_RUNNING_MSG}");
            return Ok(());
        }
        Err(error) => return Err(error).context("opening the AC EVO shared memory"),
    };

    let statics = shm.statics();
    println!("página static");
    println!("  sm_version ........ {}", c_str(&statics.sm_version));
    println!("  ac_evo_version .... {}", c_str(&statics.ac_evo_version));
    println!("  session ........... {}", statics.session);
    println!("  session_name ...... {}", c_str(&statics.session_name));
    println!("  track ............. {}", c_str(&statics.track));
    println!("  track_configuration {}", c_str(&statics.track_configuration));
    println!("  track_length_m .... {:.1}", statics.track_length_m);

    let natural = shm.graphics_natural();
    let packed4 = shm.graphics_packed4();
    println!();
    println!("página graphics");
    println!(
        "  natural: status = {}, car_model = {}",
        natural.status(),
        c_str(&natural.car_model())
    );
    println!(
        "  packed4: status = {}, car_model = {}",
        packed4.status(),
        c_str(&packed4.car_model())
    );
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// `layout`.
// ---------------------------------------------------------------------------------------------

/// Values the layout heuristics need, extracted by copy from one variant.
struct LayoutProbe {
    status: i32,
    car_model: [u8; 33],
    driver_name: [u8; 33],
    tyre_compound: [u8; 33],
    npos: f32,
    gear_int: i16,
    rpm: u16,
    /// `player_car_id_{a,b}`; both layouts agree on its offset.
    player_id: [u64; 2],
    /// Whether `player_id` appears in `car_ids`, the only field whose offset differs between
    /// the two layouts (natural 3944 vs packed(4) 3940).
    player_in_car_ids: bool,
}

impl LayoutProbe {
    fn natural(graphics: &GraphicsPageNatural) -> Self {
        // Read the tyre sub-struct by value first: `TyreState` itself is not packed.
        let tyre: TyreState = graphics.tyre_lf;
        Self {
            status: graphics.status(),
            car_model: graphics.car_model(),
            driver_name: graphics.driver_name,
            tyre_compound: tyre.tyre_compound_front,
            npos: graphics.npos(),
            gear_int: graphics.gear_int,
            rpm: graphics.rpm,
            player_id: [graphics.player_car_id_a, graphics.player_car_id_b],
            player_in_car_ids: player_in_car_ids(graphics),
        }
    }

    fn packed4(graphics: &GraphicsPagePacked4) -> Self {
        let tyre: TyreState = graphics.tyre_lf;
        Self {
            status: graphics.status(),
            car_model: graphics.car_model(),
            driver_name: graphics.driver_name,
            tyre_compound: tyre.tyre_compound_front,
            npos: graphics.npos(),
            gear_int: graphics.gear_int,
            rpm: graphics.rpm,
            player_id: [graphics.player_car_id_a, graphics.player_car_id_b],
            player_in_car_ids: player_in_car_ids(graphics),
        }
    }
}

/// `true` when the player's car UID is one of the 60 `car_ids` entries (and is non-zero).
fn player_in_car_ids<G: GraphicsView>(graphics: &G) -> bool {
    let player = graphics.player_car_id();
    player != [0, 0] && (0..60).any(|index| graphics.car_id(index) == player)
}

/// `true` when `bytes` is a C string (cut at the first NUL) made only of printable ASCII.
///
/// An empty string is accepted: the heuristic only rejects bytes that cannot be a model, driver
/// or compound name, and one empty field must not fail an otherwise correct layout.
fn is_printable_c_str(bytes: &[u8]) -> bool {
    let end = bytes.iter().position(|&byte| byte == 0).unwrap_or(bytes.len());
    bytes[..end].iter().all(|byte| (0x20..=0x7E).contains(byte))
}

/// `true` when at least one of the three text fields carries content.
fn has_any_text(probe: &LayoutProbe) -> bool {
    probe.car_model[0] != 0 || probe.driver_name[0] != 0 || probe.tyre_compound[0] != 0
}

/// `true` when the graphics RPM matches the physics RPM within 5 %, guarding near-zero values.
fn rpm_matches(graphics_rpm: u16, physics_rpm: i32) -> bool {
    let physics = f64::from(physics_rpm);
    let graphics = f64::from(graphics_rpm);
    if physics.abs() < 1.0 {
        graphics.abs() < 1.0
    } else {
        ((graphics - physics) / physics).abs() <= 0.05
    }
}

/// The five layout heuristics, in report order.
fn score_layout(probe: &LayoutProbe, physics: &PhysicsPage) -> [(&'static str, bool); 6] {
    [
        ("status ∈ 0..=3", (0..=3).contains(&probe.status)),
        (
            "strings ASCII",
            has_any_text(probe)
                && is_printable_c_str(&probe.car_model)
                && is_printable_c_str(&probe.driver_name)
                && is_printable_c_str(&probe.tyre_compound),
        ),
        (
            "npos ∈ [0,1]",
            probe.npos.is_finite() && (0.0..=1.0).contains(&probe.npos),
        ),
        ("gear_int == gear", i32::from(probe.gear_int) == physics.gear),
        ("rpm ≈ physics.rpms", rpm_matches(probe.rpm, physics.rpms)),
        ("player id ∈ car_ids", probe.player_in_car_ids),
    ]
}

fn cmd_layout() -> Result<()> {
    let shm = match AcEvoShm::open() {
        Ok(shm) => shm,
        Err(ShmError::NotRunning) => {
            println!("{NOT_RUNNING_MSG}");
            return Ok(());
        }
        Err(error) => return Err(error).context("opening the AC EVO shared memory"),
    };

    let physics = shm.physics();
    // Two independent reads so the comparison is not biased by a single copy.
    let natural = shm.graphics().natural_consistent();
    let packed4 = shm.graphics().packed4_consistent();

    let natural_probe = LayoutProbe::natural(&natural);
    let packed4_probe = LayoutProbe::packed4(&packed4);
    let natural_scores = score_layout(&natural_probe, &physics);
    let packed4_scores = score_layout(&packed4_probe, &physics);

    println!(
        "physics: gear = {}, rpms = {}, packet_id = {}",
        physics.gear, physics.rpms, physics.packet_id
    );
    println!();
    let natural_values = probe_values(&natural_probe);
    let packed4_values = probe_values(&packed4_probe);
    println!(
        "{:<19} {:<33} {:<33} {:<4} {:<4}",
        "teste", "natural", "packed4", "nat", "p4"
    );
    for (index, (name, _)) in natural_scores.iter().enumerate() {
        let natural_verdict = if natural_scores[index].1 { "ok" } else { "FAIL" };
        let packed4_verdict = if packed4_scores[index].1 { "ok" } else { "FAIL" };
        println!(
            "{:<19} {:<33} {:<33} {:<4} {:<4}",
            name, natural_values[index], packed4_values[index], natural_verdict, packed4_verdict
        );
    }

    println!();
    println!("valores lidos (natural):");
    print_probe(&natural_probe);
    println!("valores lidos (packed4):");
    print_probe(&packed4_probe);

    let natural_score = natural_scores.iter().filter(|(_, ok)| *ok).count();
    let packed4_score = packed4_scores.iter().filter(|(_, ok)| *ok).count();
    println!();
    println!("nota: natural = {natural_score}/6, packed4 = {packed4_score}/6");
    println!(
        "obs.: as duas variantes só diferem a partir de `car_ids` (offset 3944 vs 3940); os 5 primeiros          testes validam a transcrição dos campos comuns e só o último distingue o empacotamento."
    );

    // A tie, or no heuristic passing on either variant, does not justify picking a layout.
    let recommendation = match natural_score.cmp(&packed4_score) {
        std::cmp::Ordering::Greater if natural_score > 0 => "natural",
        std::cmp::Ordering::Less if packed4_score > 0 => "packed4",
        _ => "inconclusivo",
    };
    println!("RECOMENDACAO: {recommendation}");
    Ok(())
}

/// One table row per heuristic, in the same order as [`score_layout`].
fn probe_values(probe: &LayoutProbe) -> [String; 6] {
    [
        probe.status.to_string(),
        format!(
            "{:?}/{:?}/{:?}",
            c_str(&probe.car_model),
            c_str(&probe.driver_name),
            c_str(&probe.tyre_compound)
        ),
        format!("{:.4}", probe.npos),
        probe.gear_int.to_string(),
        probe.rpm.to_string(),
        format!("{:x}/{:x}", probe.player_id[0], probe.player_id[1]),
    ]
}

/// Prints the raw strings and numbers behind one variant's verdicts.
fn print_probe(probe: &LayoutProbe) {
    println!("  status ............ {}", probe.status);
    println!("  car_model ......... {:?}", c_str(&probe.car_model));
    println!("  driver_name ....... {:?}", c_str(&probe.driver_name));
    println!("  tyre_compound ..... {:?}", c_str(&probe.tyre_compound));
    println!("  npos .............. {:.4}", probe.npos);
    println!("  gear_int .......... {}", probe.gear_int);
    println!("  rpm ............... {}", probe.rpm);
    println!(
        "  player_car_id ..... {:x}/{:x}",
        probe.player_id[0], probe.player_id[1]
    );
    println!("  player em car_ids . {}", probe.player_in_car_ids);
}

// ---------------------------------------------------------------------------------------------
// `live`.
// ---------------------------------------------------------------------------------------------

/// The subset of the graphics page the live panel shows.
#[derive(Debug)]
struct GraphicsLive {
    status: i32,
    steering_percent: f32,
    steer_degrees: i32,
    npos: f32,
    tyre_slips: [f32; 4],
    car_model: [u8; 33],
}

/// Reads the graphics page with the chosen layout.
fn read_graphics_live(shm: &AcEvoShm, layout: GraphicsLayout) -> GraphicsLive {
    match layout {
        GraphicsLayout::Natural => {
            let graphics = shm.graphics_natural();
            graphics_live(&graphics)
        }
        GraphicsLayout::Packed4 => {
            let graphics = shm.graphics_packed4();
            graphics_live(&graphics)
        }
    }
}

/// Shared extraction for both graphics variants.
fn graphics_live<G: GraphicsView>(graphics: &G) -> GraphicsLive {
    let lf = graphics.tyre_lf();
    let rf = graphics.tyre_rf();
    let lr = graphics.tyre_lr();
    let rr = graphics.tyre_rr();
    GraphicsLive {
        status: graphics.status(),
        steering_percent: graphics.steering_percent(),
        steer_degrees: graphics.steer_degrees(),
        npos: graphics.npos(),
        tyre_slips: [lf.slip, rf.slip, lr.slip, rr.slip],
        car_model: graphics.car_model(),
    }
}

/// Restores the terminal even if the panel loop exits through an error.
struct TerminalGuard {
    restored: bool,
}

impl TerminalGuard {
    fn enter() -> Result<Self> {
        crossterm::terminal::enable_raw_mode().context("enabling raw mode")?;
        let mut stdout = io::stdout();
        // Undo raw mode if any of the screen switches below fail, since `Self` (and therefore
        // `Drop`) is only created once all of them succeeded.
        let screen = crossterm::execute!(
            stdout,
            crossterm::terminal::EnterAlternateScreen,
            crossterm::cursor::Hide,
            crossterm::terminal::Clear(crossterm::terminal::ClearType::All)
        );
        if let Err(error) = screen {
            let _ = crossterm::execute!(stdout, crossterm::terminal::LeaveAlternateScreen);
            let _ = crossterm::terminal::disable_raw_mode();
            return Err(error).context("entering the alternate screen");
        }
        Ok(Self { restored: false })
    }

    fn restore(&mut self) {
        if self.restored {
            return;
        }
        self.restored = true;
        let mut stdout = io::stdout();
        let _ = crossterm::execute!(
            stdout,
            crossterm::cursor::Show,
            crossterm::terminal::LeaveAlternateScreen
        );
        let _ = crossterm::terminal::disable_raw_mode();
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        self.restore();
    }
}

/// Writes one fixed panel row, clearing whatever the previous frame left there.
fn draw_row(out: &mut impl Write, row: u16, text: &str) -> io::Result<()> {
    crossterm::queue!(
        out,
        crossterm::cursor::MoveTo(0, row),
        crossterm::terminal::Clear(crossterm::terminal::ClearType::CurrentLine),
        crossterm::style::Print(text)
    )?;
    Ok(())
}

/// Decodes the game's gear encoding: `0` = R, `1` = N, `2+` = forward gears.
fn gear_label(gear: i32) -> String {
    match gear {
        0 => "R".to_string(),
        1 => "N".to_string(),
        gear if gear >= 2 => (gear - 1).to_string(),
        _ => "?".to_string(),
    }
}

/// Formats four wheel values with a fixed width.
fn wheel_values(values: [f32; 4], precision: usize) -> String {
    format!(
        "{:>10.*} {:>10.*} {:>10.*} {:>10.*}",
        precision, values[0], precision, values[1], precision, values[2], precision, values[3]
    )
}

fn cmd_live(layout: GraphicsLayout, hz: u32) -> Result<()> {
    let stop = install_stop_flag()?;
    let panel_hz = hz.clamp(1, 60);
    // Open before switching to the alternate screen so the retry messages stay visible.
    let Some(shm) = open_or_wait(&stop, None)? else {
        return Ok(());
    };
    let mut terminal = TerminalGuard::enter()?;
    // A closed or paused game shows up as a stall warning inside the panel: the mapping this
    // process holds stays valid, and a restarted game reopens the same named objects.
    let result = run_live_panel(&shm, layout, panel_hz, &stop);
    terminal.restore();
    result
}

/// Runs the panel until Ctrl+C.
fn run_live_panel(shm: &AcEvoShm, layout: GraphicsLayout, panel_hz: u32, stop: &AtomicBool) -> Result<()> {
    let panel_period = Duration::from_secs_f64(1.0 / f64::from(panel_hz));

    let mut last_physics_id: Option<i32> = None;
    let mut last_graphics_id: Option<i32> = None;
    let mut latest_physics: Option<PhysicsPage> = None;
    let mut latest_graphics: Option<GraphicsLive> = None;
    let mut physics_seen: u64 = 0;
    let mut graphics_seen: u64 = 0;
    let mut physics_hz = 0.0_f64;
    let mut graphics_hz = 0.0_f64;
    let mut bucket_start = Instant::now();
    let mut next_sample = Instant::now();
    let mut next_panel = Instant::now() + panel_period;
    let mut stall = StallMonitor::new(Instant::now());

    let stdout = io::stdout();
    let mut out = stdout.lock();

    while !stop.load(Ordering::Relaxed) {
        let now = Instant::now();
        if now >= next_sample {
            next_sample += SAMPLE_PERIOD;
            if next_sample < now {
                // Fall behind no further than one period (e.g. after a debugger pause).
                next_sample = now + SAMPLE_PERIOD;
            }

            let physics = shm.physics();
            if last_physics_id != Some(physics.packet_id) {
                last_physics_id = Some(physics.packet_id);
                physics_seen += 1;
                stall.progress(now);
                latest_physics = Some(physics);
            }
            let graphics_id = shm.graphics().packet_id();
            if last_graphics_id != Some(graphics_id) {
                last_graphics_id = Some(graphics_id);
                graphics_seen += 1;
                stall.progress(now);
                latest_graphics = Some(read_graphics_live(shm, layout));
            }
        }

        let now = Instant::now();
        if now >= next_panel {
            next_panel += panel_period;
            if next_panel < now {
                next_panel = now + panel_period;
            }

            // One-second buckets recomputed on every panel frame: `Hz = new packets / elapsed`.
            // The bucket restarts once a second of wall time has passed, so the number is a
            // rolling per-second count and never a lifetime average.
            let bucket = now.duration_since(bucket_start).as_secs_f64();
            if bucket > 1e-3 {
                physics_hz = physics_seen as f64 / bucket;
                graphics_hz = graphics_seen as f64 / bucket;
            }
            if bucket >= 1.0 {
                physics_seen = 0;
                graphics_seen = 0;
                bucket_start = now;
            }

            render_panel(
                &mut out,
                layout,
                panel_hz,
                PanelHealth {
                    physics_hz,
                    graphics_hz,
                    stalled_for: stall.stalled_for(now),
                },
                latest_physics.as_ref(),
                latest_graphics.as_ref(),
            )
            .context("drawing the live panel")?;
            out.flush().context("flushing the live panel")?;
        }

        sleep_until(next_sample.min(next_panel));
    }

    Ok(())
}

/// Update rates and stall time shown at the top of the live panel.
#[derive(Debug, Clone, Copy)]
struct PanelHealth {
    /// New physics packets per second.
    physics_hz: f64,
    /// New graphics packets per second.
    graphics_hz: f64,
    /// Time since either page last produced a new packet.
    stalled_for: Duration,
}

/// Draws the whole panel with one fixed row per value.
fn render_panel(
    out: &mut impl Write,
    layout: GraphicsLayout,
    panel_hz: u32,
    health: PanelHealth,
    physics: Option<&PhysicsPage>,
    graphics: Option<&GraphicsLive>,
) -> io::Result<()> {
    let mut row = 0u16;
    macro_rules! ln {
        ($($arg:tt)*) => {{
            draw_row(out, row, &format!($($arg)*))?;
            row = row.wrapping_add(1);
        }};
    }

    ln!("WheelJoy telemetry-dump — painel ao vivo ({panel_hz} Hz)   layout: {layout}");
    match graphics {
        Some(graphics) => ln!(
            "graphics: status {}  car_model {}",
            graphics.status,
            c_str(&graphics.car_model)
        ),
        None => ln!("graphics: aguardando dados…"),
    }
    let PanelHealth {
        physics_hz,
        graphics_hz,
        stalled_for,
    } = health;
    ln!("taxa: physics {physics_hz:6.1} Hz | graphics {graphics_hz:6.1} Hz (medida em 1 kHz)");
    if stalled_for >= LIVE_STALL_WARNING {
        ln!(
            "AVISO: sem pacotes novos há {:.0} s (jogo fechado, fora de sessão ou pausado)",
            stalled_for.as_secs_f64()
        );
    } else {
        ln!("");
    }

    match physics {
        Some(physics) => {
            ln!(
                "speed {:>7.1} km/h   gear {:>2}   gas {:.2}   brake {:.2}   steer {:+.3}",
                physics.speed_kmh,
                gear_label(physics.gear),
                physics.gas,
                physics.brake,
                physics.steer_angle
            );
        }
        None => ln!("speed      —   gear —   gas —   brake —   steer —"),
    }
    match graphics {
        Some(graphics) => ln!(
            "volante: {:+7.3} (normalizado)  |  {:+6} deg  |  npos {:.4}",
            graphics.steering_percent,
            graphics.steer_degrees,
            graphics.npos
        ),
        None => ln!("volante: —"),
    }
    ln!("");

    match physics {
        Some(physics) => {
            let wheels = ["FL", "FR", "RL", "RR"];
            ln!(
                "{:<18} {:>10} {:>10} {:>10} {:>10}",
                "",
                wheels[0],
                wheels[1],
                wheels[2],
                wheels[3]
            );
            ln!("{:<18} {}", "wheel_load (N)", wheel_values(physics.wheel_load, 1));
            ln!(
                "{:<18} {}",
                "slip_angle (deg)",
                wheel_values(physics.slip_angle.map(f32::to_degrees), 3)
            );
            ln!("{:<18} {}", "slip_ratio", wheel_values(physics.slip_ratio, 3));
            ln!("{:<18} {}", "wheel_slip", wheel_values(physics.wheel_slip, 3));
            match graphics {
                Some(graphics) => {
                    ln!("{:<18} {}", "tyre_xx.slip", wheel_values(graphics.tyre_slips, 3));
                }
                None => ln!("{:<18} —", "tyre_xx.slip"),
            }
            ln!("{:<18} {}", "fy (N)", wheel_values(physics.fy, 1));
            ln!("{:<18} {}", "mz (Nm)", wheel_values(physics.mz, 1));
            ln!("");
            ln!(
                "{:<24} {:>10.3} {:>10.3} {:>10.3}",
                "local_velocity (m/s)",
                physics.local_velocity[0],
                physics.local_velocity[1],
                physics.local_velocity[2]
            );
            ln!(
                "{:<24} {:>10.3} {:>10.3} {:>10.3}",
                "local_angular_vel(rad/s)",
                physics.local_angular_vel[0],
                physics.local_angular_vel[1],
                physics.local_angular_vel[2]
            );
            ln!(
                "{:<24} {:>10.3} {:>10.3} {:>10.3}",
                "heading/pitch/roll(deg)",
                physics.heading.to_degrees(),
                physics.pitch.to_degrees(),
                physics.roll.to_degrees()
            );

            let headings = physics.tyre_contact_heading;
            let angles =
                estimate::front_wheel_angle_deg([headings[0], headings[1]], [headings[2], headings[3]]);
            let midpoint =
                |a: [f32; 3], b: [f32; 3]| [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, (a[2] + b[2]) * 0.5];
            let front_mid = midpoint(physics.tyre_contact_point[0], physics.tyre_contact_point[1]);
            let rear_mid = midpoint(physics.tyre_contact_point[2], physics.tyre_contact_point[3]);
            let wheelbase = ((front_mid[0] - rear_mid[0]).powi(2)
                + (front_mid[1] - rear_mid[1]).powi(2)
                + (front_mid[2] - rear_mid[2]).powi(2))
            .sqrt();

            ln!("");
            ln!(
                "est. ângulo das rodas (deg): FL {:+6.2}  FR {:+6.2}  média {:+6.2}",
                angles[0],
                angles[1],
                angles[2]
            );
            ln!("est. entre-eixos (m) ..... {wheelbase:.3}");
            let saturation = front_saturation(
                [physics.wheel_load[0], physics.wheel_load[1]],
                [physics.fy[0], physics.fy[1]],
            );
            match saturation {
                Some(value) => ln!("est. saturação dianteira ... {value:.3}"),
                None => ln!("est. saturação dianteira ... —"),
            }
            // Always drawn, so the row count never changes between frames (stale rows would
            // otherwise survive on the alternate screen).
            if estimate::vectors_are_horizontal(&headings) {
                ln!("");
            } else {
                ln!("aviso: tyre_contact_heading tem componente Y dominante; a hipótese Y-up não vale");
            }
        }
        None => ln!("aguardando o primeiro pacote de física…"),
    }

    ln!("Ctrl+C para sair");
    // Reading the counter marks the final increment as used (`let _ =` avoids a dead-store lint
    // without the panic a `debug_assert!` could introduce).
    let _ = row;
    // Erase anything below the last fixed row (left over from a previous screen).
    crossterm::queue!(
        out,
        crossterm::terminal::Clear(crossterm::terminal::ClearType::FromCursorDown)
    )?;
    Ok(())
}

/// Mean `|fy| / wheel_load` of the front axle, used as an effective-friction estimate.
///
/// Takes the two arrays instead of the page so the estimate is unit-testable without reading a
/// page from the game. Wheels are `[FL, FR]`.
fn front_saturation(wheel_load: [f32; 2], fy: [f32; 2]) -> Option<f32> {
    let mut sum = 0.0_f32;
    let mut count = 0u8;
    for wheel in 0..2 {
        let load = wheel_load[wheel];
        if load.abs() >= MIN_LOAD_FOR_SATURATION_N && load.is_finite() {
            sum += fy[wheel].abs() / load;
            count += 1;
        }
    }
    if count == 0 {
        None
    } else {
        Some(sum / f32::from(count))
    }
}

// ---------------------------------------------------------------------------------------------
// `record`.
// ---------------------------------------------------------------------------------------------

/// Packet-id bookkeeping for one page.
#[derive(Debug, Default)]
struct PacketStats {
    /// How many new `packet_id` values were observed.
    detected: u64,
    /// How many of them were written.
    written: u64,
    /// How many times the counter jumped by more than one.
    gap_jumps: u64,
    /// How many counter values were skipped in those jumps.
    gap_missing: u64,
    /// Last observed counter, `None` before the first sample.
    last: Option<i32>,
}

impl PacketStats {
    /// Registers a new counter value, updating the gap accounting.
    fn observe(&mut self, packet_id: i32) {
        if let Some(previous) = self.last {
            let expected = previous.wrapping_add(1);
            if packet_id != expected {
                self.gap_jumps += 1;
                let missing = i64::from(packet_id) - i64::from(previous) - 1;
                if missing > 0 {
                    self.gap_missing += u64::try_from(missing).unwrap_or(u64::MAX);
                }
            }
        }
        self.last = Some(packet_id);
        self.detected += 1;
    }
}

/// Without new packets for this long, `live` shows a "no new data" warning.
const LIVE_STALL_WARNING: Duration = Duration::from_secs(2);

/// Without new packets for this long, `record` ends the recording (game closed, or paused too long).
const RECORD_STALL_LIMIT: Duration = Duration::from_secs(30);

/// Tracks when either page last produced a new `packet_id`.
///
/// This is the only reliable "game stopped" signal: the named mappings stay alive while this
/// process holds handles to them, so re-opening them keeps succeeding after the game exits.
#[derive(Debug, Clone, Copy)]
struct StallMonitor {
    /// Instant of the most recent new packet (or of the monitor's creation).
    last_progress: Instant,
}

impl StallMonitor {
    fn new(now: Instant) -> Self {
        Self { last_progress: now }
    }

    /// Records that a new packet was seen at `now`.
    fn progress(&mut self, now: Instant) {
        self.last_progress = now;
    }

    /// How long no new packet has been seen, as of `now`.
    fn stalled_for(&self, now: Instant) -> Duration {
        now.saturating_duration_since(self.last_progress)
    }

    /// `true` once no new packet has been seen for at least `limit`.
    fn is_stalled(&self, now: Instant, limit: Duration) -> bool {
        self.stalled_for(now) >= limit
    }
}

fn cmd_record(file: &Path, duration_secs: Option<f64>, layout: GraphicsLayout) -> Result<()> {
    let duration = parse_duration(duration_secs)?;
    let stop = install_stop_flag()?;
    let command_start = Instant::now();
    // Until the game shows up, `--duration` also caps the retry loop, so `record --duration 2`
    // with the game closed exits in about two seconds instead of looping forever.
    let open_deadline = duration.map(|duration| command_start + duration);

    let Some(shm) = open_or_wait(&stop, open_deadline)? else {
        if open_deadline.is_some() {
            println!("duração esgotada antes de o AC EVO abrir; nada foi gravado.");
        }
        return Ok(());
    };

    let output = std::fs::File::create(file)
        .with_context(|| format!("creating the recording file {}", file.display()))?;
    let graphics_size = match layout {
        GraphicsLayout::Natural => u32::try_from(core::mem::size_of::<GraphicsPageNatural>()),
        GraphicsLayout::Packed4 => u32::try_from(core::mem::size_of::<GraphicsPagePacked4>()),
    }
    .context("graphics page size does not fit in a u32")?;
    let mut writer = RecordingWriter::new(
        output,
        unix_ms_now(),
        u32::try_from(core::mem::size_of::<PhysicsPage>()).unwrap_or(u32::MAX),
        graphics_size,
        u32::try_from(core::mem::size_of::<wheeljoy_telemetry::acevo::StaticPage>()).unwrap_or(u32::MAX),
    )
    .context("writing the recording header")?;

    let record_start = Instant::now();
    // `--duration` bounds the recording itself once the game is open.
    let deadline = duration.map(|duration| record_start + duration);

    // Pages with padding are recorded from bytes copied straight out of the mapping (never from
    // the byte image of a typed copy). Buffers are allocated once, outside the sampling loop.
    let mut static_bytes = vec![0u8; core::mem::size_of::<wheeljoy_telemetry::acevo::StaticPage>()];
    let copied = shm.statics_bytes_into(&mut static_bytes);
    writer
        .write_static(&static_bytes[..copied], nanos_since(record_start))
        .context("writing the static page")?;
    let mut graphics_bytes = vec![0u8; graphics_size as usize];

    let mut physics_stats = PacketStats::default();
    let mut graphics_stats = PacketStats::default();
    let mut next_tick = Instant::now();
    let mut stall = StallMonitor::new(record_start);
    let mut game_gone = false;

    while !stop.load(Ordering::Relaxed) {
        let now = Instant::now();
        if deadline.is_some_and(|deadline| now >= deadline) {
            break;
        }

        if stall.is_stalled(now, RECORD_STALL_LIMIT) {
            game_gone = true;
            break;
        }

        let physics = shm.physics();
        if physics_stats.last != Some(physics.packet_id) {
            stall.progress(now);
            physics_stats.observe(physics.packet_id);
            writer
                .write_physics(&physics, nanos_since(record_start))
                .context("writing a physics record")?;
            physics_stats.written += 1;
        }

        let graphics_id = shm.graphics().packet_id();
        if graphics_stats.last != Some(graphics_id) {
            stall.progress(now);
            graphics_stats.observe(graphics_id);
            let copied = shm.graphics().read_bytes_into_consistent(&mut graphics_bytes);
            writer
                .write_graphics(&graphics_bytes[..copied], nanos_since(record_start))
                .context("writing a graphics record")?;
            graphics_stats.written += 1;
        }

        next_tick += SAMPLE_PERIOD;
        if next_tick < now {
            next_tick = now + SAMPLE_PERIOD;
        }
        sleep_until(next_tick);
    }

    let elapsed = record_start.elapsed();
    let records = writer.finish().context("flushing the recording")?;
    let seconds = elapsed.as_secs_f64();

    println!("gravação encerrada: {}", file.display());
    if game_gone {
        println!(
            "  gravação encerrada: nenhum pacote novo há {} s (jogo fechado, fora de sessão ou pausado).",
            RECORD_STALL_LIMIT.as_secs()
        );
    }
    println!("  duração ..... {seconds:.1} s ({records} registros)");
    println!(
        "  physics ..... {} detectados, {} gravados, {} gaps (saltos != +1), {} pacotes faltando",
        physics_stats.detected, physics_stats.written, physics_stats.gap_jumps, physics_stats.gap_missing
    );
    println!(
        "  graphics .... {} detectados, {} gravados, {} gaps (saltos != +1), {} pacotes faltando",
        graphics_stats.detected, graphics_stats.written, graphics_stats.gap_jumps, graphics_stats.gap_missing
    );
    if physics_stats.detected > 0 {
        println!(
            "  taxa média .. physics {:.1} Hz, graphics {:.1} Hz",
            physics_stats.detected as f64 / seconds.max(1e-9),
            graphics_stats.detected as f64 / seconds.max(1e-9)
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gear_encoding_is_decoded() {
        assert_eq!(gear_label(0), "R");
        assert_eq!(gear_label(1), "N");
        assert_eq!(gear_label(2), "1");
        assert_eq!(gear_label(7), "6");
        assert_eq!(gear_label(-1), "?");
    }

    #[test]
    fn printable_c_str_rejects_garbage() {
        assert!(is_printable_c_str(b"Ferrari 296 GTB\0junk"));
        // An empty field is not evidence of a wrong layout, so it is accepted.
        assert!(is_printable_c_str(b"\0"));
        assert!(!is_printable_c_str(b"\xFF\0"));
    }

    #[test]
    fn rpm_match_allows_five_percent_and_guards_zero() {
        assert!(rpm_matches(7000, 7000));
        assert!(rpm_matches(7350, 7000));
        assert!(!rpm_matches(7500, 7000));
        assert!(rpm_matches(0, 0));
        assert!(!rpm_matches(500, 0));
    }

    #[test]
    fn stall_monitor_tracks_the_last_progress() {
        let start = Instant::now();
        let mut stall = StallMonitor::new(start);
        assert!(!stall.is_stalled(start + Duration::from_secs(29), RECORD_STALL_LIMIT));
        assert!(stall.is_stalled(start + Duration::from_secs(30), RECORD_STALL_LIMIT));

        stall.progress(start + Duration::from_secs(25));
        assert_eq!(
            stall.stalled_for(start + Duration::from_secs(27)),
            Duration::from_secs(2)
        );
        assert!(!stall.is_stalled(start + Duration::from_secs(54), RECORD_STALL_LIMIT));
        assert!(stall.is_stalled(start + Duration::from_secs(55), RECORD_STALL_LIMIT));

        // A clock reading earlier than the last progress never underflows.
        assert_eq!(stall.stalled_for(start), Duration::ZERO);
    }

    #[test]
    fn packet_gaps_are_counted() {
        let mut stats = PacketStats::default();
        for packet_id in [10, 11, 12, 15, 16] {
            stats.observe(packet_id);
        }
        assert_eq!(stats.detected, 5);
        // 12 -> 15 skips 13 and 14: one jump of two missing packets.
        assert_eq!(stats.gap_jumps, 1);
        assert_eq!(stats.gap_missing, 2);
    }

    #[test]
    fn front_saturation_skips_unloaded_wheels() {
        // |1000|/1000 = 1.0 and |−250|/500 = 0.5, so the mean is 0.75.
        match front_saturation([1000.0, 500.0], [1000.0, -250.0]) {
            Some(value) => assert!((value - 0.75).abs() < 1e-6, "got {value}"),
            None => panic!("both front wheels are loaded"),
        }

        assert!(front_saturation([0.0, 0.0], [0.0, 0.0]).is_none());
    }
}
