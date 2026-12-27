#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

if [[ ! -x node_modules/.bin/prettier || ! -d node_modules/vscode-html-languageservice ]]; then
    echo "Node formatting dependencies are missing; run: npm ci" >&2
    exit 1
fi

cargo fmt --all
node scripts/format-html.mjs
node scripts/format-shell.mjs
node_modules/.bin/prettier --write --ignore-unknown '**/*.md' '**/*.json'
