#!/usr/bin/env bash
set -euo pipefail

# Runs inside a Linux distribution container (Ubuntu, Debian, Fedora, Arch, ...).
if command -v apt-get >/dev/null 2>&1; then
    export DEBIAN_FRONTEND=noninteractive
    apt-get update
    apt-get install -y --no-install-recommends ca-certificates curl gcc libc6-dev make
elif command -v dnf >/dev/null 2>&1; then
    dnf install -y ca-certificates curl gcc gcc-c++ make
elif command -v pacman >/dev/null 2>&1; then
    pacman -Syu --noconfirm --needed ca-certificates curl gcc make
elif command -v zypper >/dev/null 2>&1; then
    zypper --non-interactive install ca-certificates curl gcc make
else
    echo "Unsupported distribution: no apt-get, dnf, pacman or zypper found" >&2
    exit 1
fi

export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"
export RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
if ! command -v rustup >/dev/null 2>&1; then
    curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain 1.100.1 --component rustfmt --component clippy
    . "$CARGO_HOME/env"
fi
rustup toolchain install 1.100.1 --profile minimal --component rustfmt --component clippy
rustup default 1.100.1 >/dev/null

cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release -p tiktok-pengvin

if [[ -n "${HOST_UID:-}" && -n "${HOST_GID:-}" ]]; then
    chown -R "$HOST_UID:$HOST_GID" /src
fi
