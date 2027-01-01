# TikTok App for PengVIn

Adds a **TikTok App** tile to the in-game iFruit phone. The tile runs TikTok in [Tinydroid](https://github.com/zhinea/tinydroid) on the host PC and streams its 512×1024 screen onto the phone. Mouse, keyboard, typed text and controller input are forwarded to the Android app.

Tinydroid starts when the tile opens, stays warm after the tile closes for fast reopening, and stops with its helper processes when the game exits or after the idle timeout.

The mod only writes its own data under the PengVIn mod data folder. It never reads or writes game saves, title files or title memory.

## Screenshots

| Phone home screen | TikTok App running |
|---|---|
| ![TikTok App tile on the in-game phone home screen](preview/1.png) | ![TikTok App running with keyboard prompts](preview/2.png) |

## Features

- **TikTok App tile** on the iFruit phone with the official round TikTok Lite icon.
- **TikTok Lite or regular TikTok** can be selected in the mod settings. Both packages can stay installed.
- **Warm Tinydroid**: reopening the tile is fast. Tinydroid stops on game exit or after the idle shutdown timeout.
- **Direct launch**: once installed, Tinydroid opens `/data/app/<package>` with `--open`, so the TikTok App starts without showing the Tinydroid home screen.
- **Mouse and keyboard**: click or drag to tap and scroll, wheel for previous/next video, type directly into focused fields.
- **Controller support**: D-pad, face buttons, right shoulder and vendor-aware controller prompts.
- **Native-style HUD prompts**: English prompt column above the game's prompt rows, switching between keyboard/mouse and PlayStation, Xbox or Switch glyphs automatically.
- **Text mode**: Backspace deletes, Enter submits, Left/Right moves the text cursor, and Tab toggles the mode.
- **Login verification browser**: tinydroid in-app web pages use Chrome for Testing, a bundled browser or system Chrome/Chromium.
- **Network helper**: the mod declares `network = true`; PengVIn runs Tinydroid through its programs helper with host network access while the game keeps its own network cut.

## Requirements

- PengVIn 0.3.3 or newer with phone app ABI 1.7 or newer.
- Linux x86-64 (glibc 2.35 or newer) on a real machine. Tinydroid does not start inside a VM or container.
- A TikTok Lite package (`com.zhiliaoapp.musically.go`) or regular TikTok package (`com.zhiliaoapp.musically`) with `arm64-v8a` libraries. The all-ABI APKM includes `arm64-v8a`.
- The patched Tinydroid build. Upstream Tinydroid 0.11.5 fails TikTok startup because `http.agent` is missing ([issue #229](https://github.com/zhinea/tinydroid/issues/229), fix in [PR #250](https://github.com/zhinea/tinydroid/pull/250)), and this mod needs `--serve-unix` plus root-Back/app-close handling. Release bundles include the patched build.
- Chrome or Chromium for TikTok's in-app identity verification pages. The release installer downloads Chrome for Testing when no system Chrome/Chromium is found; for manual installs put Chromium at `data/tiktok/browser/chrome-linux64/chrome`, install system Chrome/Chromium, or set `TINYDROID_BROWSER`.

## Install from a release bundle

Release bundles contain the mod, the patched Tinydroid build, install script and license notices. The TikTok Lite APK is **not** included because it is not ours to redistribute.

1. Download `tiktok-app-<version>-linux-x64.tar.gz` from the GitHub release and extract it.

   ```sh
   tar -xzf tiktok-app-<version>-linux-x64.tar.gz
   cd tiktok-app-<version>-linux-x64
   ```

2. Put a TikTok Lite APK/APKM beside the installer, or pass its path:

   ```sh
   ./install.sh --apk /path/to/tiktok-lite.apkm
   ```

   The installer:
   - copies `libtiktok.so` and `mod.toml` to `~/.local/share/PengVIn/mods/tiktok/`;
   - copies the patched `tinydroid/` binary and `image/` to `~/.local/share/PengVIn/mods/.pengvin/data/tiktok/tinydroid/` without deleting existing TikTok login data;
   - copies the supplied TikTok Lite package to the mod data folder;
   - downloads Chrome for Testing when no system Chrome/Chromium is installed (use `--no-browser` to skip);
   - copies licenses and third-party notices into the installed mod folder.

3. Enable **TikTok App** in PengVIn Launcher -> Mods, then restart PengVIn/game if it is running.

If TikTok Lite is already installed in the mod data folder, omit `--apk`. To install only for a custom mods path, use `./install.sh --mods /path/to/mods`.

## Install from source

1. Build and test the Rust workspace:

   ```sh
   cargo test --workspace
   cargo build --release -p tiktok-pengvin
   ```

2. Install the mod files:

   ```sh
   ./install-pengvin.sh
   ```

   This installs `mods/tiktok/mod.toml` and `mods/tiktok/libtiktok.so` under `$XDG_DATA_HOME/PengVIn/mods` (normally `~/.local/share/PengVIn/mods`).

3. Put TikTok Lite, regular TikTok, or both in the mod data folder:

   ```
   ~/.local/share/PengVIn/mods/.pengvin/data/tiktok/tiktok-lite.apkm
   ~/.local/share/PengVIn/mods/.pengvin/data/tiktok/tiktok.apk
   ```

   TikTok Lite accepts `tiktok-lite.apkm`, `tiktok-lite.apk`, `tiktok-lite.xapk`, `tiktok-lite.apks`, `tiktok-lite.apk+`. Regular TikTok accepts `tiktok.apk`, `tiktok.xapk`, `tiktok.apks`, `tiktok.apkm`, `tiktok.apk+`. A symlink works too. The `TIKTOK_APK` environment variable overrides the file lookup.

4. Put patched Tinydroid where the mod can find it. Pick one:

   - Extract the patched Tinydroid folder to `~/.local/share/PengVIn/mods/.pengvin/data/tiktok/tinydroid/` so `tinydroid`, `image/`, `LICENSE` and `NOTICE` are inside.
   - Put the same folder at `~/.local/share/PengVIn/mods/tiktok/tinydroid/`.
   - Put `tinydroid` on `PATH`.
   - Set `TINYDROID_BIN` to the patched Tinydroid executable.

5. Enable **TikTok App** in PengVIn Launcher -> Mods.

The mod declares `network = true`, so PengVIn shows **Uses the internet.** on the mod page. The game runs with its network cut; the mod starts Tinydroid through PengVIn's programs helper with network access and talks to it over a Unix socket in the mod data folder. If TikTok has no connection after installing or enabling the mod, restart PengVIn so PengVIn can start its network helper before cutting the game's network.

## Controls

The phone screen stays 512×1024, the size PengVIn gives phone apps. Tinydroid runs at 228 dpi so Android lays TikTok out as a normal 360 dp phone instead of the cramped 256 dp layout at 320 dpi.

While Tinydroid starts, the phone screen shows only the centered TikTok Lite logo on the dark background. Once the screen is up, a touch cursor ring appears. While the tile is open, a native-style prompt column above the title's own prompt rows shows the current controls. It follows the last input device:

- **Keyboard/mouse:** `SELECT` Enter, `DRAG` LMB, `SCROLL` Wheel, `SWIPE` F8, `TYPE` Tab, `BACK` Esc, `CLOSE` MMB.
- **Controller:** `MOVE` D-pad (or `VIDEO` D-pad Up/Down in swipe mode), `SELECT` Cross/A, `SWIPE` R1/RB, `TYPE` Triangle/Y, `BACK` Circle/B, `CLOSE` Circle/B twice.
- **Text mode:** keyboard `SUBMIT` Enter, `DELETE` Bksp, `DONE` Tab; controller `SUBMIT` Cross/A, `DELETE` Circle/B, `CURSOR` D-pad Left/Right, `DONE` Triangle/Y.
- Controller glyphs follow the detected vendor: PlayStation shapes, Xbox letters, or Switch letters. Switch changes prompts automatically when the controller is used.
- A strip at the bottom of the phone marks swipe mode and text mode.

TikTok's login screen has nothing to scroll; swipes scroll lists and the feed.

Click a text field and type: typed characters go to the focused Android field whenever the tile is open. Typing switches to text mode automatically, so Backspace deletes, Enter submits, and Left/Right moves the text cursor. Tab (or gamepad Y) leaves text mode to return the arrow keys to the pointer or feed. While pointer or swipe mode is active, the arrow keys and W/A/S/D also move the phone; switch to text mode to keep them from moving the pointer or scrolling while editing.

The mouse drives the phone while the tile is open:

- Move the mouse to move the touch cursor.
- Left click taps at the cursor. Hold the left button and drag to scroll with a touch swipe.
- Wheel scrolls to the previous or next video.
- Right click is Android Back. Double right click closes the tile.
- Middle click closes the tile, like going back to the phone home screen.

Keys and gamepad:

| Input | Pointer mode | Swipe mode | Text mode |
|---|---|---|---|
| D-pad, arrow keys | move cursor | Up / Down: previous / next video | Left / Right: move text cursor |
| Enter / A | tap at cursor | tap at cursor | Android Enter (submit) |
| X / Space | Android Back | Android Back | Space types a space |
| Tab / pad Y | enter text mode | enter text mode | leave text mode |
| B / Esc | Android Back; closes the tile at the app root | Android Back; closes the tile at the app root | Android Backspace |
| Backspace | Android Back; press twice to close the tile | Android Back; press twice to close the tile | Android Backspace |
| Wheel | previous / next video | previous / next video | previous / next video |
| Letter keys | type into the focused field | type into the focused field | type into the focused field |

Back goes to Android first. Tinydroid turns a root Back into closing the tile instead of dropping to the emulator home screen; if TikTok ignores Back at a root screen, a second Back press within 600 ms closes the tile. Once the chosen app is installed, the worker starts Tinydroid with `--open /data/app/<package>` so TikTok opens directly without showing the Tinydroid home screen. The first launch of a new package unpacks its archive once; after that the installed app is opened directly. If Tinydroid is found on its own home screen when the tile opens, the worker restarts TikTok instead of showing a dead emulator home.

The swipe mode action is bound to F8 and the right shoulder button by default. Rebind it under PengVIn hotkeys if needed. While the tile is open, mouse input is captured by the phone so the game camera does not turn.

## Settings

- **Audio volume** (0 to 1): gain for the Tinydroid audio stream. Sound stops if the host audio stream cannot open; video keeps running.
- **Keep Tinydroid running**: keep the Tinydroid process and TikTok alive after closing the tile so reopening is instant. Turn off to stop Tinydroid every time the tile closes.
- **Idle shutdown (minutes)**: how long a closed Tinydroid process stays in memory before it is stopped while **Keep Tinydroid running** is on.
- **TikTok app**: `TikTok Lite` (default) or `TikTok regular`. Both packages can stay installed in the same Tinydroid data folder. Changing this setting stops the warm process and starts the chosen app next time the tile opens.
- **Device region**: SIM country and locale passed to Tinydroid. Default is `Indonesia` (`--sim id --locale id-ID`). Other choices are `United States`, `Singapore`, `Malaysia` and `None` (no SIM, `en-US`). Matching the region to your network helps TikTok's login risk checks. Changing it restarts the warm process; clear the app data folder for a fresh install ID before retrying login.
- **Diagnostic logging**: off by default to keep disk writes out of normal play. Turn it on while diagnosing a problem to write the mod log and `tinydroid.log`. When off, the mod skips its log lines and Tinydroid runs with `--log 8` and discarded output. Changing this setting restarts the warm Tinydroid process next time the tile opens.

Settings are under **Pause -> Settings -> PengVIn -> Mods -> TikTok App**.

## Files and logs

- Mod data: `~/.local/share/PengVIn/mods/.pengvin/data/tiktok/`
  - `tiktok-lite.apkm`, `tiktok.apk`: TikTok Lite and regular TikTok packages (or other accepted names).
  - `browser/chrome-linux64/chrome`: Chrome for Testing used for TikTok verification pages.
  - `tinydroid/tinydroid`, `tinydroid/image/`: patched Tinydroid runtime.
  - `tinydroid/data/user/0/com.zhiliaoapp.musically.go/`: TikTok Lite app data, login and local risk state. Delete while the game is closed to start with a fresh install ID.
  - `tinydroid/data/user/0/com.zhiliaoapp.musically/`: regular TikTok app data.
  - `tinydroid.log`: stdout and stderr of the spawned Tinydroid process, written only while **Diagnostic logging** is on.
- Mod log: `~/.local/share/PengVIn/mods/.pengvin/logs/tiktok.log`, written only while **Diagnostic logging** is on.
- Installed mod folder: `~/.local/share/PengVIn/mods/tiktok/`

## Login notes and limitations

- PengVIn's phone app ABI has no absolute touch callback, so touch is injected into Tinydroid through the cursor, mouse drag or swipe mode. True native touch needs a host touch hook such as iFruit Companion's renderer helper.
- PengVIn's phone app ABI has no API for adding custom rows to the title's native prompt list. The prompts are drawn on the HUD overlay in the title's prompt style and layout, and controller glyphs follow the detected pad vendor.
- Tinydroid supports only `arm64-v8a` native libraries. Pick a TikTok Lite package that includes `arm64-v8a`. It has no Google Play services, camera, microphone, sensors or root.
- Google login is unavailable because there are no Google Play services. On the Email / username tab, a username asks for the account password while an email address sends a login link to the inbox; the phone tab sends an SMS code. Accounts that only use Google or Facebook login may still be asked for another method.
- TikTok may reject Android login with error code 7, "Maximum number of attempts reached. Try again later.", even on the first try on a fresh install. It is a server-side risk check, not a local attempt counter. Tinydroid is not a Play-certified device, has no Google Play services, and reports a 512×1024, 228 dpi screen. Matching **Device region** to your network and starting with fresh app data reduces mismatches but does not guarantee that TikTok allows app login.
- TikTok's identity verification during login runs in an in-app web page. If the bundled browser is missing and the computer has no Chrome/Chromium, Continue shows "No internet connection" and returns to the login page even though native TikTok requests work.
- Tinydroid allows one device per computer, so close other Tinydroid instances before opening the tile.
- The tile is upright only. Landscape video rotation is not wired to the phone rotation key.
- The first open of a new package installs the archive and does a cold start of Tinydroid and TikTok Lite, which can take several seconds while the archive unpacks. Later opens launch the installed app directly and reconnect to the warm process.

## Build, test and release

### CI

`.github/workflows/ci.yml` runs formatting, clippy, unit tests and a release library build on a multi-distro container matrix:

- Ubuntu 22.04
- Ubuntu 24.04
- Debian 12
- Fedora
- Arch Linux

The distro container logic lives in `scripts/ci-container-test.sh`. Local equivalent:

```sh
./scripts/ci-container-test.sh
```

or run the usual checks directly on the host:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release -p tiktok-pengvin
```

### Manual release

Run **Actions -> Release -> Run workflow** and enter the version without `v` (for example `0.2.0`). The workflow:

1. Runs the multi-distro CI checks.
2. Updates `Cargo.toml` and `pengvin/mod.toml` to the entered version.
3. Builds `libtiktok.so` on Ubuntu 22.04 for broad glibc compatibility.
4. Downloads the patched Tinydroid dependency release.
5. Packages `tiktok-app-<version>-linux-x64.tar.gz` with the installer, Tinydroid and licenses.
6. Commits `chore: release v<version>`, creates tag `v<version>` and publishes the GitHub release.

The release workflow expects the patched Tinydroid asset at release tag `tinydroid-deps-0.11.5` (asset `tinydroid-linux-x64.tar.gz`). The release bundle includes `LICENSE`, `THIRD-PARTY-NOTICES.md` and `licenses/`. The TikTok Lite APK is intentionally not bundled.

The release archive can also be built locally:

```sh
scripts/package-release.sh 0.2.0 dist --tinydroid /path/to/patched/tinydroid
```

## License

The mod and its source code are licensed under **GPL-3.0-or-later**; see `LICENSE`.

Third-party components and required notices are listed in `THIRD-PARTY-NOTICES.md`:

- PengVIn Mod SDK: MIT (`sdk/pengvin-mod/LICENSE`).
- Tinydroid patched Linux build: PolyForm Noncommercial License 1.0.0. Required notices and the full third-party notice list are in `tinydroid/LICENSE` and `tinydroid/NOTICE`, with copies in `licenses/tinydroid/`. Noncommercial GitHub releases are permitted; business use needs a separate Tinydroid license.
- Chrome for Testing: downloaded by the installer from Google when needed; see `licenses/chrome-for-testing/`.
- TikTok Lite APK/APKM: not included. Obtain it yourself; this project is not affiliated with TikTok, ByteDance, Rockstar Games or Take-Two Interactive.

## Layout

- `core/`: Tinydroid wire protocol, WebSocket framing, framebuffer decode, gesture scheduler, status screens, bitmap font and tile icon.
  - `core/assets/tiktok_icon.rgba`: 128 px RGBA circular tile icon from TikTok Lite's launcher icon.
- `pengvin/`: PhoneApp registration, input mapping, native-style HUD prompts, Tinydroid process lifecycle and worker thread.
- `packaging/install.sh`: user-facing release installer.
- `scripts/`: release packaging, version bump, multi-distro CI helper.
- `licenses/`: third-party license and notice files.
- `preview/`: README screenshots.
- `sdk/pengvin-mod/`: vendored PengVIn native mod SDK (ABI 1.9).
