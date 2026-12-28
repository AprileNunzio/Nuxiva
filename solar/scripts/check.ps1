$ErrorActionPreference = "Stop"
Set-Location (Split-Path -Parent $PSScriptRoot)
cargo fmt --all --check
if ($LASTEXITCODE -ne 0) { throw "Formattazione non conforme" }
cargo clippy --workspace --all-targets --all-features -- -D warnings
if ($LASTEXITCODE -ne 0) { throw "Clippy non riuscito" }
cargo test --workspace --all-features --no-fail-fast
if ($LASTEXITCODE -ne 0) { throw "Test non riusciti" }
