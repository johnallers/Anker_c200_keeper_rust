# C200 Keeper (Rust port)

C200 Keeper is a small utility that remembers the framing of an **Anker PowerConf C200** webcam on macOS and restores it when the camera resets or reconnects.

This repository is a Rust port of [AMR-aa1405465/Anker_c200_keeper](https://github.com/AMR-aa1405465/Anker_c200_keeper) with Raycast extension scripts. The USB camera control, persistence, and background daemon are implemented in Rust; the native AppKit menu-bar app remains in Swift and launches the bundled Rust binary. Python and a separate libusb install are no longer required.

![C200 Keeper control window](assets/c200-keeper-window.png)

It includes a native Mac control window and menu-bar item with these actions:

- Save the current AnkerWork configuration
- Apply the saved configuration immediately
- Enable automatic re-application
- Disable automatic re-application
- Start the menu app automatically at login

And Raycast Script Commands for setting FOV, zoom, and pan/tilt directly.

> [!IMPORTANT]
> This project currently supports **macOS only** and specifically targets the PowerConf C200 USB identifier `291a:3369`. It is an independent community project and is not affiliated with or endorsed by Anker.

> [!NOTE]
> The native AppKit menu-bar app is included for parity with the upstream project, but it is **untested in this Rust port**. Only the CLI, background daemon, and Raycast Script Commands have been verified against a PowerConf C200. Use the CLI directly if you need tested behavior.

## Why this exists

The C200 can lose its field-of-view or custom Angle & Frame settings when it is reconnected, reset, or opened by another application. C200 Keeper stores the desired configuration on the Mac and periodically sends it back to the camera.

## Requirements

- macOS 13 or later for the menu application
- Anker PowerConf C200
- [AnkerWork](https://www.ankerwork.com/download-software) for visually choosing the initial framing
- Xcode Command Line Tools (`xcode-select --install`) for Swift and the vendored libusb build
- Rust toolchain (`rustup` from [rustup.rs](https://rustup.rs) or Homebrew)
- libusb is compiled into the binary from source; a separate `brew install libusb` is not needed

The command-line keeper itself may work on older macOS versions, but the packaged UI targets macOS 13 or later.

## Install

Clone the repository, then run:

```sh
git clone https://github.com/johnallers/Anker_c200_keeper_rust.git
cd Anker_c200_keeper_rust
./install.sh
```

The installer builds the Rust binary and native application, installs it in `/Applications` (or `~/Applications` when necessary), captures the most recent AnkerWork framing, enables both background restoration and start-at-login, and opens the app.

To install somewhere else:

```sh
INSTALL_DIR="$HOME/Applications" ./install.sh
```

## Usage

1. Open AnkerWork.
2. Select the C200 and configure either a FoV preset or **Angle & Frame**.
3. Close AnkerWork so it does not compete for camera controls.
4. Open C200 Keeper and click **Save Current Config**.
5. Leave **Auto re-apply** enabled.

At login, C200 Keeper starts quietly. Opening it from Applications brings up the control window.

### Command line

Build the binary with `cargo build --release` (or use the binary bundled in the installed app at `C200 Keeper.app/Contents/MacOS/c200-keeper`):

```sh
./target/release/c200-keeper capture
./target/release/c200-keeper apply
./target/release/c200-keeper status
./target/release/c200-keeper set-zoom 175
./target/release/c200-keeper run --interval 2
```

Zoom uses the camera's native range: `100` is 1× and `400` is 4×.

Direct camera controls (also used by the Raycast scripts):

```sh
./target/release/c200-keeper fov 65    # 65, 78, or 95
./target/release/c200-keeper zoom 175  # 100-400
./target/release/c200-keeper pantilt -3600 7200
```

### Raycast Script Commands

The scripts in `raycast-scripts/` call the `c200-keeper` binary directly over USB and do not require the background daemon or menu app to be running.

1. Build the release binary or run `./install.sh`.
2. Open Raycast → Settings → Extensions → **Script Commands**.
3. Add the `raycast-scripts` folder from this repository.

| Command | Title | Arguments |
|---|---|---|
| `c200-fov.sh` | C200 Set FOV | dropdown: 65° / 78° / 95° |
| `c200-zoom.sh` | C200 Set Zoom | text: 100-400 (100=1x, 400=4x) |
| `c200-pantilt.sh` | C200 Set Pan/Tilt | text: pan, tilt |

The scripts contain no hard-coded user paths. They resolve the binary in this order:

1. `C200_KEEPER_BIN`, if set.
2. `target/release/c200-keeper` or `target/debug/c200-keeper` in the repository.
3. `C200 Keeper.app/Contents/MacOS/c200-keeper` in `~/Applications` or `/Applications`.
4. `~/.local/bin`, `/usr/local/bin`, `/opt/homebrew/bin`, or `PATH`.

Set `C200_KEEPER_BIN=/path/to/c200-keeper` if the binary lives elsewhere.

## Saved data and logs

- Configuration: `~/Library/Application Support/C200 Keeper/framing.json`
- Logs: `~/Library/Logs/C200 Keeper/`
- Background worker: `~/Library/LaunchAgents/com.local.c200-keeper.plist`
- Login launcher: `~/Library/LaunchAgents/com.local.c200-keeper-menu-login.plist`

The JSON state format is unchanged from the Python version, so an existing saved framing continues to work. No camera images or video are captured; the utility only sends USB camera-control values.

## Uninstall

```sh
./uninstall.sh
```

The saved framing is retained by default. To remove it too:

```sh
./uninstall.sh --purge
```

## Development

Build the app without installing it:

```sh
./build_menu_app.sh
open "build/C200 Keeper.app"
```

Run the tests:

```sh
cargo test
```

Project layout:

```text
Cargo.toml                  Rust crate and dependencies
src/                        USB control, AnkerWork capture, state, daemon, CLI
MenuApp/                    Native AppKit menu/window application
raycast-scripts/            Raycast Script Commands for manual camera controls
build_menu_app.sh           Reproducible local app build
install.sh                  User-level installer
uninstall.sh                Service and application removal
*.plist.template            macOS LaunchAgent templates
```

## How it works

The C200 exposes standard UVC pan, tilt, and zoom controls, plus a vendor extension for its 65°, 78°, and 95° FoV presets. C200 Keeper uses libusb control transfers (vendored into the Rust binary) without opening the video stream.

AnkerWork's last configuration is read from its local `datainfo_A3369.ini` file only when **Save Current Config** is selected. Automatic restoration then uses C200 Keeper's own JSON copy, preventing a camera reset from being mistaken for a newly chosen preference.

## Limitations

- Do not leave AnkerWork running after saving; simultaneous control writes can conflict.
- Only macOS and the C200 USB ID `291a:3369` have been tested.
- A Windows version would require a separate system-tray UI, AnkerWork path handling, and USB driver considerations.
- The app is ad-hoc signed for local use, not notarized through the Apple Developer Program.

## Credits and License

Rust port of [AMR-aa1405465/Anker_c200_keeper](https://github.com/AMR-aa1405465/Anker_c200_keeper). MIT license; see [LICENSE](LICENSE).
