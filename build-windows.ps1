# Run from an x64 Visual Studio Developer PowerShell with Rust installed.
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot
$target = "x86_64-pc-windows-msvc"
cargo build --locked --release --target $target --bin zenmc
if ($LASTEXITCODE -ne 0) { throw "ZenMC compilation failed" }
$env:ZENMC_EXE = (Resolve-Path "target\$target\release\zenmc.exe").Path
cargo build --locked --release --target $target --bin setup --features installer
if ($LASTEXITCODE -ne 0) { throw "Setup compilation failed" }
Copy-Item -LiteralPath "target\$target\release\setup.exe" -Destination "ZenMC-Setup-x64.exe" -Force
Get-FileHash -Algorithm SHA256 -LiteralPath "ZenMC-Setup-x64.exe"
