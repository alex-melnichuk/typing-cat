# Murchyk: how it works

Murchyk is a 3D cat that sits at a keyboard and types along with you. It comes in two versions:

- **Website** (`index.html`): the cat reacts to the keyboard and mouse on the page.
- **Desktop app** (`app/`, Rust + Tauri 2): the cat lives on your desktop and reacts to the keyboard and mouse in every application. It has a tray icon, autostart and a settings window.

The two versions use two renderers that are kept in sync by hand:

| Renderer | Used by | Technology |
|---|---|---|
| `app/ui/cat-engine.js` | website | three.js r128 (WebGL) |
| `app/src-tauri/src/cat/` | desktop app | native Rust, winit + OpenGL 3.3 (or GLES 3) |

`src/cat/engine.rs` is a line-by-line port of `cat-engine.js`. **Any change to how the cat looks or behaves must be made in both engines.** A pixel-comparison tool checks that they still match (see [Section 5](#5-building-testing-and-debugging)).

---

## 1. Files

```text
index.html                      website: the page, coat picker, outline toggle, "Put to sleep"
app/
  README.md                     short version: building, features, input access
  dist/                         prebuilt macOS archive (Murchyk-macos-arm64.zip)
  tools/compare/                pixel comparison of the native cat vs. cat-engine.js
  ui/                           web assets embedded into the app (frontendDist)
    cat-engine.js               website cat engine: three.js scene, animation, coats, API
    phones-data.js              headphone models (strict JSON array), shared by both engines
    cat.html                    legacy: old WebView cat window, no longer loaded by the app
    settings.html               settings window
    i18n.js                     settings UI translations and coat names: uk, ru, en, pl, de
    vendor/three.min.js         three.js r128 (local copy, works offline)
  src-tauri/
    tauri.conf.json             app config: no windows at startup, icons, bundling
    capabilities/default.json   permissions for the settings window
    Cargo.toml                  dependencies
    build.rs                    Tauri build script
    fonts/                      Noto Sans Bold, DejaVu Sans Bold (+ licenses) for key letters
    src/main.rs                 entry point: cat-process modes; on Linux, XWayland and sg re-exec
    src/lib.rs                  main logic: settings, tray, settings window, background threads
    src/catproc.rs              spawns the cat process, talks to it, restarts it if it crashes
    src/cat/                    the native cat renderer (runs as a separate process)
      mod.rs                    window (winit + glutin), event loop, JSON protocol, snapshots
      engine.rs                 scene, state, animation (port of cat-engine.js)
      geom.rs                   geometry and curves (exact copies of three.js r128 algorithms)
      coats.rs                  coats and patterns (tiny-skia instead of canvas)
      scene.rs                  minimal three.js-style scene graph (nodes, meshes)
      gl.rs                     drawing: 4x MSAA, outline as a separate pass
      overlay.rs                overlays: key letters, "Z Z Z", hearts
      phones.rs                 headphones: builds a model from ui/phones-data.js (port of buildPhones)
    src/settings.rs             settings: fields, limits, JSON persistence
    src/input.rs                global keyboard and mouse (evdev / rdev / CGEventTap)
    src/layout.rs               Linux: character for a key in the current layout (XKB, GNOME)
    src/fullscreen.rs           is the foreground app fullscreen (Windows, X11)
    src/music.rs                is music playing and how loud (MPRIS + pactl / peak meter / CoreAudio)
    src/shell_helper.rs         GNOME extension client and installer
    src/i18n.rs                 tray menu labels: uk, ru, en, pl, de
    gnome-extension/            GNOME Shell extension (cursor and fullscreen detection on Wayland)
    icons/                      app icons; tray.png is a white silhouette for the tray
```

---

## 2. The cat engine

This section describes `cat-engine.js`. The native engine in `src/cat/` reproduces the same scene, geometry and behavior.

### 2.1 Scene

- All materials are flat, unlit colors (`MeshBasicMaterial` in three.js), like an illustration.
- The camera is a perspective camera with `fov` 23–27°. It sits at `(0, 5, 10.2)` and looks slightly down at `(-0.1, 1.25, 0.45)`.
- The desktop app frames the cat tighter (`zoom 0.82`).

### 2.2 How the cat is built

| Part | Construction |
|---|---|
| Body | A surface of revolution (`ParametricGeometry`). Width, front and back are given as profile tables by height and smoothed with a spline, which gives a pear-shaped silhouette: wide bottom, narrower neck. |
| Head | A flattened sphere with semi-axes `0.86 × 0.66 × 0.7`. |
| Ears | Cones (`LatheGeometry`) flattened by half, plus a smaller inner cone in the `inner` color (pink for light-colored cats). |
| Eyes, pupils | "Decals": a disc whose vertices are projected onto the head ellipsoid with a small offset, so the eye follows the curvature of the head as it turns. |
| Whiskers | Thin tubes. The part above the head is light; the tips can take the fur color. |
| Front legs | Tubes along a quadratic curve from shoulder to paw. Underneath is a wider tube in the outline color, rendered inside-out (`BackSide`), which produces the thin grey outline. The outline only appears below the chest. |
| Paws | Two ellipsoids: a pad in the `patch` color and a slightly larger outline. |
| Hind legs | The same paws at the base of the body, static. |
| Tail | A tube along a `CatmullRomCurve3`. When the cat sleeps, the tail points blend smoothly into a "lying down" pose. Can have a different tip color (`tailTip`). |
| Keyboard | Rounded boxes facing the cat, so from the viewer's side the keyboard is upside down. The orange keys are Enter and `` ` ``. |
| Mouse | An ellipsoid with an outline, a scroll wheel and a left button that lights up on click. |

The body sits in a `shear` group that gets a **shear** matrix: it leans forward while typing and sideways toward the mouse. The head is a child group with the **inverse** shear, so it moves with the body without being skewed. The tail and hind legs are separate and are not sheared.

### 2.3 Coats

`COATS` contains 15 coats plus `custom`. Fields:

- `fur`: fur
- `patch`: paws
- `eye`: eyes
- `line`: leg outline
- `inner`: inside of the ears
- `whisker`, `whiskerOut`: whiskers
- `ear`, `tail`, `tailTip`: ears, tail, tail tip
- `pawL`, `pawR`: individual paws
- `leg`, `legFade`: the color legs darken to toward the bottom
- `pattern`, `stripe`, `patchA`, `patchB`, `mask`: pattern type and its colors
- `sw`: the swatch shown on the coat button

Patterns are drawn onto two 256×256 textures, one for the body and one for the head (`CanvasTexture` on the website, tiny-skia in the native engine):

- `tabby`: crescent-shaped stripes along the back and sides, three stripes on top of the head.
- `calico`: large oval patches in two colors.
- `tortie` (the "Mottled" coat): patches with wavy edges, an ellipse plus bumps around its edge.
- `points`: a dark mask on the face (radial gradient). Ears, tail and lower legs take the mask color; legs darken toward the bottom via vertex colors.

### 2.4 Outline

An optional outline around the whole silhouette: cat, keyboard and mouse.

1. The scene is rendered into a texture (with MSAA if WebGL2 is available; the native renderer uses 4x MSAA).
2. A full-screen shader samples 8 neighboring points at the configured distance.
3. Where the current pixel is empty but a neighbor is opaque, it draws the outline color.

### 2.5 Behavior (`frame`, every frame)

- **Typing.** The key decides which paw strikes: keys on the cat's left are hit by the paw on the viewer's right, and vice versa. A strike is 30 ms of lifting the paw and 46 ms of hitting the key. The key lights up and its letter pops up above it (see [3.4](#34-global-keyboard-and-mouse-inputrs)). While you keep typing (less than 0.9 s between keys), the paws are **tucked against the chest** between strikes; afterwards the cat sits up straight. While typing, the cat leans slightly forward and toward the keys, and its head and eyes look at the keyboard.
- **Mouse.** While the mouse moves, the left paw rests on the mouse and moves it. The body shifts toward the mouse, and the head turns to follow the cursor relative to its own position on screen, without tilting over. Scrolling makes the paw "roll" the wheel.
- **Idle.** Every 6–14 s the cat does something random: looks left or right, tilts its head, twitches an ear, **licks its paw** (right paw at the mouth, eyes closed, head bobbing, tongue visible), or stares. It also blinks, breathes and sways its tail.
- **Petting** (hold the mouse button on the head): eyes closed, head bobbing, hearts.
- **Music.** While something plays, the cat wears headphones: one of 11 models from `phones-data.js` (studio, retro wood, gamer RGB with a mic, kids with cat ears, aviator headset, Hi-Fi open-back, premium white, 70s foam, DJ, winter earmuffs, Walkman), chosen in the settings. A model is built from parts: cushion ring with fabric, beveled shell, trim ring, cap and logo, fork with screws and slider, headband with a pad and seam, cable (it runs down behind the cat) or mic. Each cup sits on the head ellipsoid with its cushion pressed in; the band follows the skull behind the ears. When music starts the headphones fade in just above the head, lower onto it and close the cups; when it stops they do the reverse (cups spread, a small lift, fade out) in 0.9 s, staying inside the window. The native renderer blends such see-through materials after the opaque ones, back to front, like three.js. When it is loud (level ≥ 0.5) and nobody is typing, using the mouse or petting it, the cat sways at its own tempo (108 bpm, not synced to the beat): body and head lean side to side, the head bobs, it taps its paws, its tail sways and its eyes are half closed. Loud music keeps the cat awake but does not wake it up. No random idle actions while it dances.
- **Sleep** (after 5 minutes of inactivity in the app, 25 s on the website): head drops, eyes close, tail lies down, "Z Z Z".
- **Frame rate.** Full rate while something is animating, 30 fps when idle, 10 fps while asleep.

### 2.6 API (`createCat(stage, { sleepMs, zoom })`)

| Method | What it does |
|---|---|
| `keyDown(code, text)` / `keyUp(code)` | A key. `code` uses the `KeyboardEvent.code` format; `text` is the typed character. |
| `pointer(x, y)` | Cursor in scene coordinates (−1…1); `null` means no cursor. |
| `mouseMoved(dx, dy)`, `mouseButton(down)`, `wheel(dir)` | Mouse input. |
| `hitTest(e)`, `pressAt(e)`, `releaseVirtual()` | Clicks on the head or on a drawn key. |
| `pet(on)`, `sleep()`, `wake()`, `act(name)` | Pet, put to sleep, wake up, start an action (`lick`, `stare`, ...). |
| `setPhones(id)` | Headphone model, an id from `phones-data.js`; `phones` lists the models. |
| `music(on, level)` | Music is playing (headphones); `level` 0…1 is the loudness, from 0.5 the cat sways. |
| `setCoat(id \| object)`, `setOutline({on, color, width})` | Appearance. |

An action started with `act` is not interrupted by mouse movement, only by typing, sleep or petting. Otherwise the "Let it groom" button in the settings could never be clicked: moving the mouse to the button would cancel the action immediately.

---

## 3. The desktop app

### 3.1 Architecture: two processes

The app runs as two processes from the same executable:

- **Main process** (Tauri, `src/lib.rs`): settings, tray icon, settings window, global keyboard and mouse (`input.rs`), cursor tracking, fullscreen detection, saving settings. It creates no windows at startup (`"windows": []` in `tauri.conf.json`). The settings window is a WebView that exists only while it is open.
- **Cat process** (`murchyk --cat-renderer`, `src/cat/`): a native winit window with an OpenGL 3.3 core context (falls back to GLES 3.0), no WebView. It draws the cat and handles mouse interaction on the cat itself.

`catproc.rs` spawns the cat process and talks to it over JSON lines: commands go to its stdin, replies come back on its stdout. If the cat process exits, it is restarted after one second. If it crashes within 5 seconds of starting 5 times in a row, the main process gives up. When the main process exits, it closes the cat's stdin and the cat exits on its own (it is killed after about 0.5 s if it does not).

`app/ui/cat.html` is the old WebView cat window. Nothing loads it anymore; it is only still bundled because `ui/` is the frontend directory.

### 3.2 Communication

```text
settings.html ──invoke──► main process (lib.rs) ──stdin (JSON lines)──► cat process (src/cat)
settings.html ◄──"settings" event──┘     ▲                                    │
                                         └─────────stdout (JSON lines)────────┘
```

**Tauri commands** (called from `settings.html`):

- `get_settings`, `set_settings(patch)`: read settings, or change some of them.
- `open_settings`: open the settings window.
- `reset_position`: move the cat back to the corner.
- `cat_action`: an action for the cat (`sleep`, `lick`, ...).
- `input_backend`, `grant_input_access`: which input backend is active, and granting input access (Linux).
- `shell_helper_status`, `install_shell_helper`: the GNOME extension.
- `audio_apps`: apps that play sound, for the "chosen apps" music mode.
- `debug_log`: print a message to the console (only with `MURCHYK_DEBUG`).
- `quit_app`: quit.

`set_settings` merges the patch into the current settings, clamps values (`normalized`), applies them, saves the file, emits a `settings` event to WebView windows and sends the new settings to the cat process.

**Main process → cat process** (field `t`):

| Message | Meaning |
|---|---|
| `settings` | full settings (coat, scale, opacity, click-through, layer, outline) |
| `visible` | show or hide the cat window |
| `pos` | move the window to `x, y` (physical pixels) |
| `cursor` | cursor relative to the cat window (−1…1), `inside`, `exact`, and screen position |
| `input` | a global key, mouse button or wheel event |
| `action` | `sleep`, `lick`, ... |
| `backend` | name of the input backend (affects hover detection) |
| `music` | `on` (something is playing) and `level` (loudness 0…1) |

**Cat process → main process:**

| Message | Meaning |
|---|---|
| `ready` | window created; the main process replies with the full state |
| `rect` | window position, size and display scale factor |
| `openSettings` | right click on the cat |
| `scale` | Ctrl + wheel over the cat changed the size |
| `hide` | the window was closed; the cat is hidden, the app keeps running |

### 3.3 The cat window

- Transparent, no decorations, not resizable, never takes focus, not shown in the taskbar. On X11 it also gets skip-taskbar, skip-pager and sticky (all workspaces) hints.
- **Size** = 300×312 logical pixels × scale (20–300 %). Min and max size are set to exactly that size.
- **Resizing keeps the cat in place.** When the scale changes, the main process computes the new position from the **saved** position and the old scale, keeping the bottom center fixed, and sends `pos`.
- **Position.** The cat process reports its position (`rect`) after moves; the main process stores it only while the cat is shown and saves it to disk every 0.8 s if it changed. When the cat is shown again it goes back to the saved position. If that position is off-screen or (0, 0), the cat goes to the bottom-right corner of the primary monitor.
- **Window placement on X11/XWayland.** Before mapping, the window's position is marked as user-specified (`USPosition` in `WM_NORMAL_HINTS`); otherwise Mutter centers new windows. The position is also set again after showing, and for 1.5 s after showing any move by the window manager is reverted.
- **Mouse on the cat:**
  - press and drag: moves the window (dragging starts only after the cursor moves 4 px, because starting it on a short click makes the window stick to the cursor under XWayland/GNOME);
  - hold on the head: pet;
  - click a drawn key: press it;
  - right click: open settings;
  - Ctrl + wheel: change size.
- **Layer:** "always on top" (`AlwaysOnTop`) or "desktop only" (`AlwaysOnBottom`). Some window managers reset this after showing, so it is re-applied every time the window is shown.
- **Click-through** disables hit testing on the window (`set_cursor_hittest(false)`), so clicks go to whatever is underneath.
- While hidden, the cat process draws nothing at all.

### 3.4 Global keyboard and mouse (`input.rs`)

Events are only forwarded to the cat process. Nothing is recorded or sent anywhere.

| Platform | Input source |
|---|---|
| Linux, with access to `/dev/input` (`input` group) | **evdev**: reads keyboards and mice directly. Works on Wayland too, in every application. |
| Linux, without access | **rdev** (X11 XRecord): only events in X11 windows. |
| Windows | rdev, works out of the box. |
| macOS | Native **CGEventTap** (listen-only). rdev is not used on macOS because it crashes on macOS 14+ (it calls the TIS API off the main thread). Requires the **Input Monitoring** permission. |

Key codes (Linux input-event-codes, `rdev::Key`, macOS virtual key codes) are translated to the browser's `KeyboardEvent.code` format.

**Letter above the key, respecting the keyboard layout** (`layout.rs`, Linux). Neither evdev nor rdev knows the active layout, so:

1. The table "key → characters in each layout" comes from the X server's XKB (`xkb_get_map`).
2. The active layout comes from XKB (`xkb_get_state`), and on GNOME from `gsettings org.gnome.desktop.input-sources mru-sources` (polled every 0.4 s). XWayland only learns about a layout switch while an X window has focus, whereas GNOME always updates `mru-sources`.
3. The resulting keysym is converted to a character: Latin, Latin-2 (Polish letters), Cyrillic, Unicode keysyms.

Windows and macOS report the typed character themselves.

**macOS: restart the Mac after granting Input Monitoring.** After installing Murchyk and allowing it under
System Settings → Privacy & Security → Input Monitoring, macOS does not apply the permission to the app
right away: Murchyk does not start (or starts without seeing any keys) until the computer is restarted.
Quitting and reopening the app is not enough; reboot once, and from then on it starts normally.

**Input access without logging out again.** On Linux, a new group membership only applies after logging in again. So at startup, if the user is already listed in the `input` group (`/etc/group`) but the app cannot read `/dev/input` yet, it re-executes itself via `sg input`, which grants the group immediately. The "Grant access" button in the settings runs `pkexec gpasswd -a $USER input` (asks for a password) and then restarts the app the same way.

### 3.5 Cursor: where the cat looks

The main process polls the cursor position every 33 ms (every 200 ms once the cursor has been still for about a second, and not at all while the cat is hidden) and sends it to the cat process relative to the window bounds (−1…1). Sources, in order:

1. **GNOME extension** (if installed and active, `ua.murchyk.Pointer` on D-Bus): the exact cursor position over any window (`global.get_pointer()`). GNOME coordinates are logical and X coordinates are physical, so the ratio between them is calibrated automatically whenever both positions are known at the same time.
2. **X11 cursor position** (Tauri `cursor_position`). On Wayland it is only correct over X windows and over the cat itself.
3. **Virtual cursor**: the last real position plus mouse motion from `/dev/input` (×1.6 to approximate system acceleration), clamped to the monitors. It is approximate and can drift until the cursor passes over an X window again.

### 3.6 Opacity

There are two opacity values: normal, and "while the cursor is over the cat". The cat process applies opacity when drawing and fades between the two in 180 ms. The cat counts as hovered when:

- the main process reports the cursor inside the window (`inside`, only from **real** positions: the GNOME extension or X11, never the virtual cursor), or the cat window itself receives cursor events;
- only actual changes of the on-screen cursor position count as movement;
- without a reliable source (no GNOME extension, no evdev), hover lasts 2 s after the last movement. On Wayland there is otherwise no way to tell a still cursor over the cat from a cursor that left long ago.

In click-through mode the window receives no mouse events, so hover relies entirely on the main process's cursor data (reliable on X11, and on GNOME Wayland only with the extension).

### 3.7 Fullscreen apps

Every 0.8 s, if "Don't cover full-screen apps" is enabled:

- **GNOME + extension:** `global.display.focus_window.is_fullscreen()`; also sees Wayland windows.
- **Linux X11:** `_NET_ACTIVE_WINDOW` → `_NET_WM_STATE` contains `_NET_WM_STATE_FULLSCREEN`.
- **Windows:** the foreground window covers the whole monitor (excluding the desktop, `Progman`/`WorkerW`).
- **macOS:** not detected.

While such an app is in the foreground, the cat is hidden.

### 3.7.1 Music (`music.rs`)

While the cat is shown and the "Headphones while music plays" setting is on, the main process checks what is playing and sends `music` to the cat process when the state changes. **No sound is recorded or analysed**: on GNOME any audio capture, even of the output monitor, shows the microphone indicator, and Murchyk does not need the audio itself.

| Platform | "Playing" | Loudness |
|---|---|---|
| Linux (every 1 s) | MPRIS players on the session bus (`PlaybackStatus == Playing`), plus PulseAudio/PipeWire playback streams (`pactl -f json list sink-inputs`) that are not corked, muted or notification sounds. A stream of an app that has an MPRIS player (matched by PID or binary name) is judged by MPRIS only, because a paused browser tab can keep its stream open. | output device volume × stream volume × MPRIS player volume |
| Windows (every 250 ms) | the default output device's peak meter (`IAudioMeterInformation`, a level meter, not a capture) is above silence | system volume (`IAudioEndpointVolume`), 0 if muted |
| macOS (every 1 s) | CoreAudio `kAudioDevicePropertyDeviceIsRunningSomewhere` on the default output device | system volume |

**Two modes** (setting `musicMode`):

- **Any sound** (`global`): everything above; the cat sways from loudness 0.5.
- **Chosen apps** (`apps`, Linux only; elsewhere it works like `global`): only the apps ticked in the settings count, at any volume, and the level sent to the cat is 1.0, so it always sways. An app is identified by its process name in lower case: for an MPRIS player the `comm` of the bus name owner, for a stream `application.process.binary`, or the name in brackets of "PipeWire ALSA [AIMP]". The settings window lists the apps that have a player or a stream right now (Tauri command `audio_apps`, refreshed every 3 s) plus the ones already chosen.

Sound has to last 1.2 s before the headphones go on (so a notification beep does not count) and be gone for 4 s before they come off (pauses between tracks). Loudness is on the volume-slider scale; from 0.5 the cat counts it as loud. `cargo test --lib live_music -- --ignored --nocapture` prints what the detector sees right now.

The website cannot see system audio; its "Play music" button plays a small synthesized groove at the cat's tempo and calls `cat.music(true, 0.8)`.

### 3.8 GNOME extension (`gnome-extension/`)

A small GNOME Shell extension (GNOME 45–50). It registers `ua.murchyk.Pointer` on the session bus with two methods: `Get() → (x, y)` and `Fullscreen() → b`. It exposes nothing else.

The install button in the settings copies it to `~/.local/share/gnome-shell/extensions/murchyk-pointer@murchyk.ua/` and adds it to `org.gnome.shell enabled-extensions`. On Wayland, GNOME only picks up new extensions at login, so you need to log out and back in once.

### 3.9 Tray, autostart, languages

- **Tray** (while the app runs): Show/Hide cat, "Click through the cat", "Always on top", Settings, Quit (English labels shown). Left click opens the settings (where the platform supports it). The menu is rebuilt after every settings change. On macOS the icon is a template image; the app runs as an accessory (no Dock icon).
- **Autostart:** `tauri-plugin-autostart` (Linux: `~/.config/autostart/Murchyk.desktop`, Windows: registry, macOS: LaunchAgent).
- **Single instance:** starting the app again just opens the settings of the running instance.
- **First run:** the settings window opens automatically.
- **Languages:** the tray menu and the settings window are localized in uk, ru, en, pl and de. The default is the system language (`sys-locale`), falling back to English. Settings UI and coat names are in `ui/i18n.js`; tray labels are in `src/i18n.rs`.

### 3.10 Settings (`settings.json`)

| Field | Values |
|---|---|
| `coat`, `custom` | coat id; colors (`fur`, `patch`, `eye`) for the custom coat |
| `scale` | 0.2–3.0 |
| `opacity`, `hoverOpacity` | 0.1–1 and 0.05–1 |
| `clickThrough` | click through the cat |
| `layer` | `top` / `desktop` |
| `avoidFullscreen`, `autostart`, `visible` | true / false |
| `music` | headphones and swaying to music (default true) |
| `musicMode` | `global` (any sound; sways from 50 % loudness) / `apps` (only `musicApps`, at any volume) |
| `musicApps` | apps for the `apps` mode: process names in lower case (`aimp`, `firefox`, `chrome`, ...) |
| `phones` | headphone model: `studio`, `wood`, `gamer`, `kids`, `aviator`, `hifi`, `premium`, `vintage`, `dj`, `winter`, `walkman` |
| `language` | `uk` / `ru` / `en` / `pl` / `de` |
| `outline`, `outlineColor`, `outlineWidth` | outline (0.5–4 px) |
| `x`, `y` | window position (physical pixels) |

File location:

- Linux: `~/.config/ua.murchyk.desktop/settings.json`
- Windows: `%APPDATA%\ua.murchyk.desktop\settings.json`
- macOS: `~/Library/Application Support/ua.murchyk.desktop/settings.json`

### 3.11 Linux and Wayland notes

On a Wayland session the app runs through **XWayland**: the main process sets `GDK_BACKEND=x11`, and the cat process forces winit's X11 backend. Wayland does not let an app keep a window above others, place it at an arbitrary position, or let clicks pass through it. Set `MURCHYK_WAYLAND=1` to disable this.

XWayland comes with limitations; this is how the app works around them:

| Limitation | Workaround |
|---|---|
| Keys pressed in other (Wayland) windows are not visible | evdev (`/dev/input`), `input` group, re-exec via `sg` |
| Active keyboard layout is not visible | XKB + GNOME `mru-sources` |
| Cursor over other windows is not visible | GNOME extension; without it, the virtual cursor |
| Fullscreen Wayland windows are not visible | GNOME extension |

The main process also sets `WEBKIT_DISABLE_DMABUF_RENDERER=1` (unless already set) to avoid WebKitGTK rendering problems.

Build dependencies on Linux: `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libxtst-dev`, plus OpenGL (Mesa or a GPU driver).

---

## 4. The website

Open `index.html` directly in a browser; no server or build step is needed. It loads `app/ui/vendor/three.min.js` and `app/ui/cat-engine.js` and creates the cat with `createCat(stage, { sleepMs: 25000 })`.

---

## 5. Building, testing and debugging

```sh
cd app/src-tauri
cargo run                                          # run
cargo build --release                              # binary: target/release/murchyk
cargo install tauri-cli --version "^2" && cargo tauri build   # installers
cargo test --lib                                   # unit tests (keysym -> character, mru-sources parsing)
cargo test --lib live_ -- --ignored --nocapture    # live XKB: what keys produce right now
cargo check --target x86_64-pc-windows-msvc        # check that the code compiles for Windows
```

### Comparing the native cat with the website

```sh
murchyk --cat-snapshot script.json outdir
```

renders frames from a scenario to PNG files without showing a window.

`app/tools/compare/run.sh` runs the same scenarios through both engines and diffs them pixel by pixel. The website side runs `cat-engine.js` in headless Chrome with time and `Math.random` replaced, so frames are deterministic. Requirements: a built `target/release/murchyk`, `google-chrome`, and `python3` with Pillow and numpy.

```sh
app/tools/compare/run.sh                 # all scenarios
app/tools/compare/run.sh typing sleep    # selected scenarios
```

Scenarios: `idle coats typing mouse sleep pet outline lick look music phones`. Results go to `/tmp/murchyk-compare` (override with `OUT=...`); `diff/` shows website, native and difference side by side.

### Environment variables

| Variable | Effect |
|---|---|
| `MURCHYK_DEBUG=1` | Logs scale, cat window rect and input backend every 1.5 s, plus the chosen OpenGL config, default placement, and messages sent via `debug_log`. |
| `MURCHYK_CONFIG_DIR=/path` | Separate settings directory and no single-instance lock, so a test copy can run next to your normal one. |
| `MURCHYK_WAYLAND=1` | Do not switch to XWayland. |
| `MURCHYK_SG=1` | Set automatically after the `sg` re-exec to prevent a restart loop. |
