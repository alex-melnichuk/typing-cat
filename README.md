# Murchyk — a desktop cat that types along with you

<p align="center">
  <img src="docs/demo.gif" alt="Murchyk typing on a tiny keyboard" width="360">
</p>

Murchyk is a small 3D cat that sits on your desktop behind a tiny keyboard.
Type anywhere and the cat types the same keys. Move the mouse and it reaches for it.
Leave it alone and it falls asleep.

**[▶ Try it in the browser](https://alex-melnichuk.github.io/typing-cat/)**: the web version runs entirely in the page.

## Download

Get the latest build from **[Releases](https://github.com/alex-melnichuk/typing-cat/releases/latest)**:

| OS | File |
|---|---|
| Windows | `Murchyk_x.y.z_x64-setup.exe` (or `.msi`) |
| macOS (Apple Silicon) | `Murchyk_x.y.z_aarch64.dmg` |
| macOS (Intel) | `Murchyk_x.y.z_x64.dmg` |
| Linux (Debian / Ubuntu) | `Murchyk_x.y.z_amd64.deb` |
| Linux (Fedora / openSUSE) | `Murchyk-x.y.z-1.x86_64.rpm` |
| Linux (any) | `Murchyk_x.y.z_amd64.AppImage` |

The builds are not code-signed yet, so the first launch needs one extra step:

- **Windows**: SmartScreen says "Windows protected your PC". Click **More info → Run anyway**.
- **macOS**: right-click the app → **Open**, or run `xattr -cr /Applications/Murchyk.app`. Then allow
  **Input Monitoring** in System Settings → Privacy & Security and **restart the Mac**: the app will not start until you do.
- **Linux AppImage**: `chmod +x Murchyk_*.AppImage` and run it.

## Features

- Mirrors your typing in any application, key by key, plus mouse moves, clicks and scrolling
- Idle life: falls asleep after a while, licks its paw, looks around, twitches its ears
- Puts on headphones while music plays, and sways along when it is loud and you are not typing. React to any sound, or only to apps you choose (for example your music player) at any volume. 11 headphone models. Nothing is recorded: it only reads playback state and volume

  <p align="center"><img src="docs/headphones.gif" alt="Murchyk in different headphones, swaying to music" width="360"></p>

- Hold its head to pet it; drag it anywhere on the screen; right-click opens settings
- 15 coats (tuxedo, orange tabby, calico, siamese, tortoiseshell, …) or your own fur, paw and eye colours
- Optional outline, size (`Ctrl` + mouse wheel over the cat), opacity, and a separate opacity when the cursor is over it
- Click-through mode, "always on top" or "desktop only" layer
- Hides itself when a full-screen application is open
- Tray menu and autostart; UI in English, Ukrainian, Polish, German and Russian
- Light on resources: the cat is drawn natively with OpenGL, not in a browser view

## Two versions

| | Where | Engine |
|---|---|---|
| **Web** | [`index.html`](index.html) | three.js ([`app/ui/cat-engine.js`](app/ui/cat-engine.js)) |
| **Desktop** | [`app/`](app) | Rust + [Tauri 2](https://tauri.app), cat renderer in [`app/src-tauri/src/cat/`](app/src-tauri/src/cat) (winit + OpenGL) |

The desktop renderer is a line-by-line port of the web engine. A pixel-diff harness
([`app/tools/compare/`](app/tools/compare)) keeps the two identical, so a change to the cat's look
or behaviour must go into **both** `cat-engine.js` and `engine.rs`.

## Run

### Web

Open `index.html` in a browser. It needs no build step or server.

### Desktop

Requirements: a recent stable [Rust](https://rustup.rs) toolchain and OpenGL 3.3 / GLES 3.

On Debian / Ubuntu also install:

```sh
sudo apt install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libxtst-dev
```

Then:

```sh
cd app/src-tauri
cargo run --release
```

To build installers (`.deb`, `.AppImage`, `.msi`, `.dmg`, … depending on the platform):

```sh
cargo install tauri-cli --version "^2"
cargo tauri build
```

### Platform notes

- **Linux / X11**: everything works out of the box.
- **Linux / Wayland (GNOME)**: Wayland does not let apps see global input. Murchyk offers two opt-in helpers in its settings:
  a tiny GNOME Shell extension (cursor position and full-screen detection), and access to input devices
  via the `input` group (keyboard in every app).
- **macOS**: needs the Input Monitoring permission (System Settings → Privacy & Security → Input Monitoring).
  After granting it, **restart the Mac**: until then the app will not start.
- **Windows**: built through Tauri like the other platforms.

## Privacy

Murchyk reacts to key presses but never records, stores or sends them anywhere. Key events are only used to
animate the cat and are dropped immediately. There is no network code.

## Docs

- [`HOW-IT-WORKS.md`](HOW-IT-WORKS.md): architecture, input backends, platform quirks, debugging
- [`app/README.md`](app/README.md): desktop app layout and build details
