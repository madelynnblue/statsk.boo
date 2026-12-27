#!/usr/bin/env bash
set -uo pipefail

cd "$(dirname "$0")/.."

status=0

if ! cargo fmt --all -- --check; then
    echo "Rust files are not formatted; run ./scripts/format.sh" >&2
    status=1
fi

if [[ ! -x node_modules/.bin/prettier || ! -d node_modules/vscode-html-languageservice ]]; then
    echo "Node formatting dependencies are missing; run: npm ci" >&2
    exit 1
fi

if ! node scripts/format-html.mjs --check; then
    status=1
fi

if ! node scripts/format-shell.mjs --check; then
    status=1
fi

if ! node_modules/.bin/prettier --check --ignore-unknown '**/*.md' '**/*.json'; then
    status=1
fi

exit "$status"
