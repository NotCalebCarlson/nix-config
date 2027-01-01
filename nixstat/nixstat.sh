#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
exec nix-shell "${SCRIPT_DIR}/shell.nix" --run "cd '${SCRIPT_DIR}' && cargo run --release -- $*"
