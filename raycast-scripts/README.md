# Raycast Script Commands

Manual controls for the Anker PowerConf C200, wired up as [Raycast Script Commands](https://developers.raycast.com/basics/create-a-script-command). Each script calls the `c200-keeper` binary directly over USB, independent of whether the menu app or background daemon is running.

## Setup

1. Build or install C200 Keeper:
   - run `./install.sh` in this repository (installs the app and bundled binary), or
   - run `cargo build --release` (leaves the binary at `target/release/c200-keeper`).
2. Open Raycast → Settings → Extensions → **Script Commands**.
3. Click **Add Script Directory** and select this `raycast-scripts` folder.
4. The commands below will appear in Raycast's command palette.

## Commands

| Command | Title | Arguments |
|---|---|---|
| `c200-fov.sh` | C200 Set FOV | dropdown: 65° / 78° / 95° |
| `c200-zoom.sh` | C200 Set Zoom | text: 100-400 (100=1x, 400=4x) |
| `c200-pantilt.sh` | C200 Set Pan/Tilt | text: pan, tilt |

## How the scripts find the binary

No user-specific paths are hard-coded. Each script resolves `c200-keeper` in this order:

1. `C200_KEEPER_BIN`, if set (must be an executable path).
2. `target/release/c200-keeper` or `target/debug/c200-keeper` in this repository.
3. The binary inside an installed app bundle in `~/Applications` or `/Applications`.
4. `~/.local/bin`, `/usr/local/bin`, `/opt/homebrew/bin`, or `PATH`.

Set `C200_KEEPER_BIN=/path/to/c200-keeper` in the environment Raycast launches with if you keep the binary somewhere else.

## Requirements

- Anker PowerConf C200 connected via USB.
- A built or installed `c200-keeper` binary (see Setup).
- No Python or separately installed libusb is required; libusb is compiled into the binary.
