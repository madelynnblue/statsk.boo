#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")"

if ! command -v cargo-watch >/dev/null 2>&1; then
    echo "cargo-watch is required; install it with: cargo install cargo-watch" >&2
    exit 1
fi

if [[ ! -f .env ]]; then
    echo "missing .env; see README.md for the required setup" >&2
    exit 1
fi

set -a
source .env
set +a

# Template rebuilds should not re-run the WFTDA/Drive sync loops. This keeps
# the dev server local unless .env (or the caller) explicitly enables sync.
export WFTDA_SYNC_ENABLED="${WFTDA_SYNC_ENABLED:-false}"

# export RUST_LOG=debug

exec cargo watch \
    --watch src \
    --watch templates \
    --watch migrations \
    --watch assets \
    --watch Cargo.toml \
    --watch Cargo.lock \
    --exec "run --bin statskboo"
