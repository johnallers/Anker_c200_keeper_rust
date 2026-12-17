#!/bin/bash

# Required parameters:
# @raycast.schemaVersion 1
# @raycast.title C200 Set FOV
# @raycast.mode compact

# Optional parameters:
# @raycast.icon 🎥
# @raycast.argument1 { "type": "dropdown", "placeholder": "Degrees", "data": [{"title": "65°", "value": "65"}, {"title": "78°", "value": "78"}, {"title": "95°", "value": "95"}] }

# Documentation:
# @raycast.description Set Anker PowerConf C200 field of view
# @raycast.author c200-keeper

set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ROOT_DIR=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)

if [ -n "${C200_KEEPER_BIN:-}" ]; then
    if [ ! -x "$C200_KEEPER_BIN" ]; then
        echo "C200_KEEPER_BIN is not executable: $C200_KEEPER_BIN" >&2
        exit 127
    fi
    KEEPER=$C200_KEEPER_BIN
else
    KEEPER=
    for candidate in \
        "$ROOT_DIR/target/release/c200-keeper" \
        "$ROOT_DIR/target/debug/c200-keeper" \
        "$HOME/Applications/C200 Keeper.app/Contents/MacOS/c200-keeper" \
        "/Applications/C200 Keeper.app/Contents/MacOS/c200-keeper" \
        "$HOME/.local/bin/c200-keeper" \
        "/usr/local/bin/c200-keeper" \
        "/opt/homebrew/bin/c200-keeper"; do
        if [ -x "$candidate" ]; then
            KEEPER=$candidate
            break
        fi
    done
    if [ -z "$KEEPER" ] && command -v c200-keeper >/dev/null 2>&1; then
        KEEPER=$(command -v c200-keeper)
    fi
    if [ -z "$KEEPER" ]; then
        echo "c200-keeper not found. Install C200 Keeper, build the release binary, or set C200_KEEPER_BIN." >&2
        exit 127
    fi
fi

exec "$KEEPER" fov "$1"
