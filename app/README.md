# Murchyk desktop app

A 3D cat that sits on your desktop and types along with you in any application.

Rust + [Tauri 2](https://tauri.app) handle the tray, the settings window and global input. The cat itself is rendered natively (OpenGL, no WebView) by a separate process started from the same executable: `murchyk --cat-renderer`.

For a detailed walkthrough of the internals, see [`../HOW-IT-WORKS.md`](../HOW-IT-WORKS.md).

## Architecture

- **Main process** (`src-tauri/src/lib.rs`): tray icon, settings window (a WebView that exists only while it is open), global keyboard and mouse (`input.rs`), cursor tracking, fullscreen detection, saving settings.
- **Cat process** (`src-tauri/src/cat/`): a winit window with OpenGL 3.3 (or GLES 3) and the cat engine. The main process spawns it (`catproc.rs`), sends commands as JSON lines over stdin, receives replies over stdout, and restarts it if it crashes.
  - `cat/engine.rs`: scene, state and animation, a line-by-line port of `ui/cat-engine.js`
  - `cat/geom.rs`: geometry and curves (exact copies of the three.js r128 algorithms)
  - `cat/coats.rs`: coats and patterns (tiny-skia instead of canvas)
  - `cat/gl.rs`: drawing (4x MSAA, outline as a separate pass)
  - `cat/overlay.rs`: key letters, "Z Z Z", hearts
- **Website** (`../index.html`) still uses `ui/cat-engine.js` (three.js).

> **Any change to how the cat looks or behaves must be made in both engines:** `ui/cat-engine.js` and `src-tauri/src/cat/engine.rs`.

`ui/cat.html` is the old WebView cat window and is no longer loaded by the app.

### Checking that the native cat matches the website

```sh
murchyk --cat-snapshot scenario.json outdir
```

renders frames from a scenario to PNG files without showing a window. `tools/compare/run.sh` runs the same scenarios through `cat-engine.js` in headless Chrome (with time and `Math.random` replaced) and compares the frames pixel by pixel. It needs a built `src-tauri/target/release/murchyk`, `google-chrome`, and `python3` with Pillow and numpy.

## Building and running

```sh
cd app/src-tauri
cargo run                 # run
cargo build --release     # binary: target/release/murchyk

# installers (.deb/.rpm/.AppImage, .msi/.exe, .dmg):
cargo install tauri-cli --version "^2"
cargo tauri build
```

### Linux

Install `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libxtst-dev` and make sure OpenGL is available (Mesa or your GPU driver).

### macOS (Apple Silicon), cross-compiled from Linux

```sh
cargo zigbuild --release --target aarch64-apple-darwin
```

This needs zig, cargo-zigbuild and the macOS SDK in `SDKROOT`. `Murchyk.app` is then assembled by hand and ad-hoc signed with `rcodesign sign`. A prebuilt archive is at `dist/Murchyk-macos-arm64.zip`.

## Features

- Tray icon while the app is running: show/hide, click through the cat, always on top, settings, quit.
- Starts automatically with the system (optional).
- 15 coats plus custom colors; optional outline around the cat, keyboard and mouse.
- Drag the cat with the mouse, pet it (hold the mouse button on its head), right click opens the settings.
- Click-through mode: the cat ignores the mouse and clicks go to the window below.
- Separate opacity for normal and hover state (also works in click-through mode).
- Always on top, or on the desktop only.
- Hides while a fullscreen app is in the foreground (Windows, Linux/X11, and GNOME on Wayland with the GNOME extension).
- Headphones while music plays; sways when it is loud (≥ 50 %) and you are not typing. No audio is recorded: Linux reads MPRIS and PulseAudio/PipeWire streams (`pactl`), Windows the output peak meter, macOS CoreAudio; loudness is the volume level. Can be turned off in the settings.
- Size 20–300 % (slider, or Ctrl + mouse wheel over the cat).
- Tray menu and settings are localized: Ukrainian, Russian, English, Polish, German (`uk`, `ru`, `en`, `pl`, `de`). The system language is used by default, falling back to English.

Settings are stored in `settings.json` in:

- Linux: `~/.config/ua.murchyk.desktop/`
- Windows: `%APPDATA%\ua.murchyk.desktop\`
- macOS: `~/Library/Application Support/ua.murchyk.desktop/`

## Keyboard and mouse input from other apps

The cat receives global keyboard and mouse events. Nothing is recorded or sent anywhere.

- **Windows:** works out of the box.
- **macOS:** allow **Input Monitoring** for Murchyk in System Settings → Privacy & Security, then **restart the Mac**.
  Until the reboot the app will not start: macOS only applies the new permission after a restart.
- **Linux:** works best through `/dev/input`, which also works on Wayland:

  ```sh
  sudo usermod -aG input $USER
  ```

  The app picks up the new group on its next start (it re-launches itself via `sg input`), so you do not have to log out. The "Grant access" button in the settings does the same through `pkexec`.

  Without this, the cat only sees key presses in X11 windows.

  On Wayland the app runs through XWayland, because otherwise it cannot keep its window above others or let clicks pass through it. Set `MURCHYK_WAYLAND=1` to disable this.

  On GNOME Wayland, the optional GNOME Shell extension (installed from the settings window) gives the cat the exact cursor position over all windows and lets it detect fullscreen apps. Log out and back in once after installing it.

## Fonts

Noto Sans Bold (SIL Open Font License) and DejaVu Sans Bold (Bitstream Vera license) are embedded for the letters shown above keys. License texts: `src-tauri/fonts/*-LICENSE.txt`.
