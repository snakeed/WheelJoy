//! Diagnostic CLI that prints the raw Assetto Corsa EVO shared-memory layout
//! (implemented in task 002; see `docs/tasks/002-*.md`).
// CLI tool: allowed to unwrap/expect in its own setup (AGENTS.md §4 allows
// unwrap/expect in `main` of CLI tools; lints are workspace-wide, so we opt out here).
#![allow(clippy::unwrap_used, clippy::expect_used)]

fn main() {
    let version = env!("CARGO_PKG_VERSION");
    println!("telemetry-dump {version}");
}
