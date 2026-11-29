# Smooth Screenshot

A macOS <kbd>Cmd</kbd>+<kbd>Shift</kbd>+<kbd>4</kbd> style screenshot tool for Windows.

Press a shortcut, the screen freezes, pick a region, window or whole screen, and the
image goes to the clipboard and to `Pictures\Screenshots`.

Captures go through **Windows.Graphics.Capture**, so GPU-rendered windows (browsers,
Electron apps, games) come out correctly instead of black, as they often do with
GDI-based tools.

## Usage

### Resident mode (default)

```
smooth-screenshot.exe
```

The app sits in the notification area. Press <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>4</kbd>
to capture. Right-click the tray icon to open the screenshots folder or the log, or to quit.

### One-shot mode

```
smooth-screenshot.exe --once
```

Freezes the screen immediately, captures once and exits. Nothing stays running.
Use this if you'd rather bind the shortcut in your own launcher or hotkey tool.

### Initial mode

Both modes accept the mode the overlay opens in (default `region`):

```
smooth-screenshot.exe --once window
smooth-screenshot.exe --once screen
smooth-screenshot.exe --mode window      # resident; applies to each hotkey press
```

| Argument            | Meaning                               |
| ------------------- | ------------------------------------- |
| `--once`, `-1`      | Capture once and exit                 |
| `region`, `r`       | Start in region mode                  |
| `window`, `w`       | Start in window mode                  |
| `screen`, `s`       | Start in screen mode                  |
| `--mode <m>`, `-m`  | Same as passing the mode on its own   |

### In the overlay

| Input            | Action                                                     |
| ---------------- | ---------------------------------------------------------- |
| Drag             | Region mode: select an area                                |
| Click            | Window mode: capture the highlighted window                |
|                  | Screen mode: capture the monitor under the cursor          |
| <kbd>Space</kbd> | Cycle region → window → screen                             |
| <kbd>Esc</kbd>, right click | Cancel                                          |

The cursor shows the current mode: a crosshair for region, a hand for window and screen.

Window mode captures the window itself, so parts hidden behind other windows are
included. If that fails, it falls back to cropping the frozen screen.

## Output

- **File:** `Pictures\Screenshots\Screenshot YYYY-MM-DD HHMMSS.png`
  (the same folder the built-in Snipping Tool uses)
- **Clipboard:** both a bitmap (`CF_DIB`, for most apps) and `PNG` (keeps transparency
  for apps that read it)

## Logs

`%LOCALAPPDATA%\SmoothScreenshot\smooth-screenshot.log`

Startup, each capture (freeze time, selection, saved path), cancellations and errors.
The file rotates to `smooth-screenshot.old.log` once it passes 1 MiB. Debug builds also
log mode switches and print everything to the console.

## Requirements

- Windows 10 version 1903 or later
- Windows 11 to hide the yellow capture border (older versions show it briefly)

## Install

### Download

Get `smooth-screenshot.exe` from the
[latest release](https://github.com/pantyetta/smooth-screenshot/releases/latest) and put it
anywhere. It is a single exe with no installer.

### With cargo

Requires a Rust toolchain with the MSVC target (the source is built on your machine).

```
cargo install --git https://github.com/pantyetta/smooth-screenshot --bin smooth-screenshot
```

This installs the latest release from `main` to `%USERPROFILE%\.cargo\bin\smooth-screenshot.exe`.
Run the same command again to update. Add `--tag v0.1.0` to pin a version.

## Build from source

```
git clone https://github.com/pantyetta/smooth-screenshot
cd smooth-screenshot
cargo build --release
```

To install your local checkout (rebuilding then won't touch the installed copy, which
gives a launcher a stable path):

```
cargo install --path . --bin smooth-screenshot
```

### capture-test

A small CLI for checking capture methods side by side. It writes PNGs to `./captures/`.

```
cargo run --bin capture-test -- list                    # visible windows
cargo run --bin capture-test -- full                    # each monitor + composited
cargo run --bin capture-test -- window "<title>"        # WGC vs GDI for one window
cargo run --bin capture-test -- cursor 5                # window under cursor after 5s
cargo run --bin capture-test -- region <x> <y> <w> <h>  # region of the virtual screen
```

For each image it reports the share of black pixels. That number shows the difference
between WGC and GDI: on GPU-rendered windows, plain GDI `PrintWindow` comes out ~100% black.

## Known limitations

- DRM-protected video (e.g. streaming services) captures as black. This is enforced by
  Windows.
- Games in exclusive fullscreen may not be capturable; borderless or windowed works.
- The screen freezes roughly 150 ms after the hotkey in resident mode and roughly
  300 ms after launch with `--once`, so it isn't instant.
- Setups with monitors at different scaling factors haven't been tested.

## Development and releases

Branches:

```
feat/* ──PR──▶ dev ──PR──▶ main
                       └─ merging into main publishes a release
```

- Commit messages follow [Conventional Commits](https://www.conventionalcommits.org/)
  (`feat:`, `fix:`, `docs:`, `ci:`, ...). [git-cliff](https://git-cliff.org/) reads them
  to decide the next version and to write the release notes (see `cliff.toml`).
- PRs into `dev` or `main` run CI: `cargo fmt --check`, `cargo clippy -D warnings` and a
  release build.
- Opening or updating the `dev` → `main` PR bumps `Cargo.toml` / `Cargo.lock` and commits
  `chore(release): x.y.z` to `dev`, so the PR shows the version it will release:
  - `feat!:` or a `BREAKING CHANGE:` footer → major (minor while on 0.x)
  - `feat:` → minor
  - anything else → patch
- Merge `dev` → `main` with **Create a merge commit** (not squash or rebase), so the two
  branches keep sharing history. The merge tags `vX.Y.Z`, builds the exe and publishes a
  GitHub Release with it attached.
