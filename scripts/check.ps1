# Local verification script for WheelJoy (Windows PowerShell 5.1 compatible).
# Runs the four mandatory commands from AGENTS.md section 3 in sequence,
# stopping at the first failure and exiting with a non-zero code.
$ErrorActionPreference = "Stop"

function Invoke-Step {
    param([string]$Name, [scriptblock]$Block)
    Write-Host "==> $Name"
    & $Block
    if ($LASTEXITCODE -ne 0) {
        Write-Host "FAILED: $Name (exit code $LASTEXITCODE)"
        exit $LASTEXITCODE
    }
}

Invoke-Step "cargo fmt --all -- --check" { cargo fmt --all -- --check }
Invoke-Step "cargo clippy --workspace --all-targets -- -D warnings" { cargo clippy --workspace --all-targets -- -D warnings }
Invoke-Step "cargo test --workspace" { cargo test --workspace }
Invoke-Step "cargo build --workspace" { cargo build --workspace }

Write-Host "All checks passed."
exit 0
