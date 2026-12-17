#!/bin/sh
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
APP_NAME="C200 Keeper.app"
if [ -z "${INSTALL_DIR:-}" ]; then
    if [ -w /Applications ]; then
        INSTALL_DIR=/Applications
    else
        INSTALL_DIR="$HOME/Applications"
    fi
fi
APP="$INSTALL_DIR/$APP_NAME"
WORKER_LABEL=com.local.c200-keeper
LOGIN_LABEL=com.local.c200-keeper-menu-login

reload_agent() {
    label=$1
    plist=$2
    launchctl bootout "gui/$(id -u)/$label" 2>/dev/null || true
    attempts=0
    while launchctl print "gui/$(id -u)/$label" >/dev/null 2>&1 && [ "$attempts" -lt 20 ]; do
        sleep 0.1
        attempts=$((attempts + 1))
    done
    attempts=0
    until launchctl bootstrap "gui/$(id -u)" "$plist"; do
        attempts=$((attempts + 1))
        if [ "$attempts" -ge 3 ]; then
            echo "Could not start $label" >&2
            return 1
        fi
        sleep 0.5
    done
}

"$ROOT/build_menu_app.sh" >/dev/null
mkdir -p "$INSTALL_DIR" "$HOME/Library/LaunchAgents" "$HOME/Library/Logs/C200 Keeper"
rm -rf "$APP"
ditto "$ROOT/build/$APP_NAME" "$APP"

WORKER_AGENT="$HOME/Library/LaunchAgents/$WORKER_LABEL.plist"
sed -e "s|__BIN__|$APP/Contents/MacOS/c200-keeper|g" \
    -e "s|__HOME__|$HOME|g" "$ROOT/launchagent.plist.template" > "$WORKER_AGENT"

LOGIN_AGENT="$HOME/Library/LaunchAgents/$LOGIN_LABEL.plist"
ESCAPED_APP=$(printf '%s' "$APP" | sed 's/&/\&amp;/g; s/</\&lt;/g; s/>/\&gt;/g')
sed "s|__APP_PATH__|$ESCAPED_APP|g" "$ROOT/loginagent.plist.template" > "$LOGIN_AGENT"

"$APP/Contents/MacOS/c200-keeper" capture
reload_agent "$WORKER_LABEL" "$WORKER_AGENT"
reload_agent "$LOGIN_LABEL" "$LOGIN_AGENT"
open -a "$APP"

echo "C200 Keeper installed at: $APP"
