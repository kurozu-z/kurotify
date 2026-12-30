<#
.SYNOPSIS
    Builds Linux x86_64 release packages for Kurotify using Docker Desktop (Ubuntu 24.04).
.DESCRIPTION
    Compiles the workspace in an isolated Ubuntu 24.04 container using persistent Docker
    volumes for Cargo cache and Linux build artifacts (so Windows target/ is untouched),
    then packages .deb, .rpm, Arch .pkg.tar.zst, .AppImage, .tar.gz, raw binary, and
    SHA256SUMS.txt into dist\linux\.
.PARAMETER RunTests
    Also runs `cargo test --locked --workspace` inside the Linux container before packaging.
#>
[CmdletBinding()]
param(
    [switch]$RunTests
)

$ErrorActionPreference = "Stop"

$Root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$DistLinux = Join-Path $Root "dist\linux"

Write-Host "Checking Docker daemon..." -ForegroundColor Cyan
$dockerInfo = & docker info 2>&1
if ($LASTEXITCODE -ne 0) {
    Write-Error @"
Docker Desktop is not running.
Start Docker Desktop on Windows, wait until the whale icon says 'Engine running', and re-run:
  .\scripts\build-linux-docker.ps1
"@
    exit 1
}

New-Item -ItemType Directory -Force -Path $DistLinux | Out-Null

$testStep = if ($RunTests) {
    "echo '=== Running Linux unit tests ===' && cargo test --locked --workspace && "
} else {
    ""
}

$buildScript = @"
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive
export CARGO_HOME=/cache/cargo
export RUSTUP_HOME=/cache/rustup
export PATH="/cache/cargo/bin:\$PATH"
export CARGO_TARGET_DIR=/cache/target-linux

echo '=== Installing Linux build dependencies ==='
apt-get update -qq
apt-get install -y -qq --no-install-recommends \
    ca-certificates build-essential pkg-config \
    libasound2-dev libssl-dev libxkbcommon-dev \
    libwayland-dev libx11-dev libvulkan-dev \
    libzstd-dev zlib1g-dev rpm libarchive-tools file curl zstd

if ! command -v cargo >/dev/null 2>&1; then
    echo '=== Installing Rust stable toolchain ==='
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable
fi
rustc --version
cargo --version

cd /src
${testStep}echo '=== Building Kurotify (Linux x86_64 release) ==='
cargo build --locked --release --workspace

echo '=== Packaging Linux release artifacts ==='
chmod +x scripts/package-linux.sh
GLIBC_MIN=2.39 CARGO_TARGET_DIR=/cache/target-linux bash scripts/package-linux.sh

echo '=== Done! Output in dist/linux/ ==='
ls -lh /src/dist/linux/
"@

# Normalize CRLF -> LF for bash inside Linux container
$buildScriptLf = $buildScript -replace "`r`n", "`n"

Write-Host "Starting Ubuntu 24.04 Linux build container..." -ForegroundColor Cyan
& docker run --rm `
    -v "${Root}:/src" `
    -v "kurotify-linux-cargo:/cache/cargo" `
    -v "kurotify-linux-rustup:/cache/rustup" `
    -v "kurotify-linux-target:/cache/target-linux" `
    -w /src `
    ubuntu:24.04 `
    bash -c $buildScriptLf

if ($LASTEXITCODE -ne 0) {
    Write-Error "Linux Docker build failed with exit code $LASTEXITCODE"
    exit $LASTEXITCODE
}

Write-Host "`nLinux release packages are ready in: $DistLinux" -ForegroundColor Green
Get-ChildItem $DistLinux | Format-Table Name, Length, LastWriteTime -AutoSize
