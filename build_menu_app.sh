#!/bin/sh
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
BUILD="$ROOT/build"
APP="$BUILD/C200 Keeper.app"
CONTENTS="$APP/Contents"

CARGO_BIN=${CARGO:-}
if [ -z "$CARGO_BIN" ]; then
    if command -v cargo >/dev/null 2>&1; then
        CARGO_BIN=$(command -v cargo)
    elif [ -x "$HOME/.cargo/bin/cargo" ]; then
        CARGO_BIN="$HOME/.cargo/bin/cargo"
    else
        echo "Rust toolchain is required. Install it from https://rustup.rs" >&2
        exit 1
    fi
fi

"$CARGO_BIN" build --release --locked --manifest-path "$ROOT/Cargo.toml"

rm -rf "$APP"
mkdir -p "$CONTENTS/MacOS" "$CONTENTS/Resources"
xcrun swiftc -O -framework AppKit "$ROOT/MenuApp/main.swift" -o "$CONTENTS/MacOS/C200 Keeper"
cp "$ROOT/target/release/c200-keeper" "$CONTENTS/MacOS/c200-keeper"
cp "$ROOT/README.md" "$CONTENTS/Resources/"

sed "s/__VERSION__/1.0.0/g" "$ROOT/MenuApp/Info.plist.template" > "$CONTENTS/Info.plist"
codesign --force --deep --sign - "$APP"
echo "$APP"
