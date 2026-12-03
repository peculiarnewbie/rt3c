#!/usr/bin/env bash
# Builds the browser app into target/web with Rune's own web build script, at the pinned Rune rev.
#   scripts/web.sh [--dev] [--watch]      then serve: python3 -m http.server 8000 -d target/web
# Needs: rustup target wasm32-unknown-unknown, wasm-bindgen-cli at Cargo.lock's version, Python 3.11+.
set -euo pipefail
cd "$(dirname "$0")/.."
rev=$(sed -n 's/^rune = .*rev = "\([0-9a-f]*\)".*/\1/p' Cargo.toml)
script=$(ls -d "${CARGO_HOME:-$HOME/.cargo}"/git/checkouts/rune-*/"${rev:0:7}"/scripts/web-build.sh 2>/dev/null | head -1)
[ -n "$script" ] || { echo "Rune $rev not checked out yet: run cargo build first" >&2; exit 1; }
exec "$script" rt3c-web --out target/web "$@"
