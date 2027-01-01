# TikTok Lite for PengVIn

Adds a TikTok Lite tile to the in-game iFruit phone. The tile runs TikTok Lite in [Tinydroid](https://github.com/zhinea/tinydroid) on the host PC and shows its 512×1024 screen on the phone. Phone presses and typed text are forwarded to Tinydroid. Tinydroid starts when the tile first opens, stays warm after the tile closes for fast reopening, and stops with its helper processes when the game exits or the idle time runs out.

The mod only writes its own data under the PengVIn mod data folder. It never reads or writes game saves, title files or title memory.

## Requirements

- PengVIn 0.3.3 or newer with phone app ABI 1.7 or newer.
- Tinydroid on a real Linux machine. Tinydroid does not start inside a VM or container.
- A TikTok Lite package (`com.zhiliaoapp.musically.go`) or regular TikTok package (`com.zhiliaoapp.musically`), with arm64-v8a libraries. The all-ABI APKM includes arm64-v8a. Single APK files start fastest; `.xapk`, `.apks` and `.apkm` archives are installed by Tinydroid on first use.
- TikTok on Tinydroid 0.11.5 currently fails at startup because `http.agent` is missing ([issue #229](https://github.com/zhinea/tinydroid/issues/229), fix in [PR #250](https://github.com/zhinea/tinydroid/pull/250)). Use a Tinydroid build that includes the fix and `--serve-unix` so the mod can talk to it from PengVIn's isolated game network.
- Tinydroid shows in-app web pages (including TikTok's identity verification during login) with Chrome or Chromium on the computer. Put a Chromium build at `data/tiktok/browser/chrome-linux64/chrome` (or `browser/chrome/chrome`, `browser/chrome`) under the mod data folder, or install system Chrome/Chromium, or set `TINYDROID_BROWSER`; without one those pages show `ERR_INTERNET_DISCONNECTED`.

## Install

1. Build and install the mod:

   ```sh
   cargo test --workspace
   ./install-pengvin.sh
   ```

   This installs `mods/tiktok/mod.toml` and `mods/tiktok/libtiktok.so` under `$XDG_DATA_HOME/PengVIn/mods` (normally `~/.local/share/PengVIn/mods`).

2. Put TikTok Lite, regular TikTok, or both in the mod data folder:

   ```
   ~/.local/share/PengVIn/mods/.pengvin/data/tiktok/tiktok-lite.apkm
   ~/.local/share/PengVIn/mods/.pengvin/data/tiktok/tiktok.apk
   ```

   A symlink works too. TikTok Lite accepts `tiktok-lite.apkm`, `tiktok-lite.apk`, `tiktok-lite.xapk`, `tiktok-lite.apks`, `tiktok-lite.apk+`. Regular TikTok accepts `tiktok.apk`, `tiktok.xapk`, `tiktok.apks`, `tiktok.apkm`, `tiktok.apk+`. Choose which one the tile opens under **TikTok app** in the mod settings. The `TIKTOK_APK` environment variable overrides the file lookup.

3. Put Tinydroid where the mod can find it. Pick one:

   - Extract the release, rename its folder to `tinydroid`, and place it at `~/.local/share/PengVIn/mods/.pengvin/data/tiktok/tinydroid/` so `tinydroid` and `image/` are inside.
   - Place the same folder at `~/.local/share/PengVIn/mods/tiktok/tinydroid/`.
   - Put `tinydroid` on `PATH`.
   - Set `TINYDROID_BIN` to the Tinydroid executable.

4. Enable **TikTok Lite** in PengVIn Launcher → Mods. The TikTok Lite tile appears on the in-game phone home screen.

The mod declares `network = true`, so PengVIn shows **Uses the internet.** on the mod page. The game itself runs with its network cut; the mod starts Tinydroid through PengVIn's programs helper with network access and talks to it over a Unix socket in the mod data folder. If TikTok has no connection after installing or enabling the mod, restart PengVIn so PengVIn can start its network helper before cutting the game's network.

## Controls

The phone screen stays 512×1024, the size PengVIn gives phone apps. Tinydroid runs at 228 dpi so Android lays TikTok out as a normal 360 dp wide phone instead of the cramped 256 dp layout at 320 dpi.

While Tinydroid starts, the phone screen shows only the centered TikTok Lite logo on the dark background. Once the screen is up, it shows a touch cursor ring. While the tile is open, a native-style prompt column above the title's own prompt rows shows the current controls. It follows the last input device: keyboard/mouse prompts (`SELECT`, `DRAG`, `SCROLL`, `SWIPE`, `TYPE`, `BACK`, `CLOSE`) or controller glyphs for the detected vendor (`MOVE` or `VIDEO`, `SELECT`, `SWIPE`, `TYPE`, `BACK`, `CLOSE`; `SUBMIT`, `DELETE`, `CURSOR`, `DONE` in text mode). A strip at the bottom of the phone marks swipe mode and text mode. TikTok's login screen has nothing to scroll; swipes scroll lists and the feed. While the tile is open the mod blocks game keys, so typing letters such as `M` does not open the game map or trigger other game controls; phone keys and PengVIn hotkeys still work.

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

## Files and logs

- Mod data: `~/.local/share/PengVIn/mods/.pengvin/data/tiktok/`
  - `tiktok-lite.apkm`, `tiktok.apk`: TikTok Lite and regular TikTok packages (or other accepted names).
  - `tinydroid/data/user/0/com.zhiliaoapp.musically.go/`: TikTok Lite app data, login and local risk state. Delete while the game is closed to start with a fresh install ID.
  - `tinydroid/data/user/0/com.zhiliaoapp.musically/`: regular TikTok app data.
  - `tinydroid/`: Tinydroid storage, including TikTok app data and login.
  - `tinydroid.log`: stdout and stderr of the spawned Tinydroid process.
- Mod log: `~/.local/share/PengVIn/mods/.pengvin/logs/tiktok.log`
- Settings: Pause → Settings → PengVIn → Mods → TikTok Lite.

## Layout

- `core/`: Tinydroid wire protocol, WebSocket framing, framebuffer decode, gesture scheduler, status screens, bitmap font and tile icon. No PengVIn dependency.
  - `core/assets/tiktok_icon.rgba`: 128 px RGBA tile icon from TikTok Lite's launcher icon.
- `pengvin/`: PhoneApp registration, input mapping, Tinydroid process lifecycle and worker thread.
- `sdk/pengvin-mod/`: vendored PengVIn native mod SDK (ABI 1.9).

## Limitations

- PengVIn's phone app ABI has no absolute touch callback, so touch is injected into Tinydroid through the cursor, mouse drag or swipe mode. True native touch needs a host touch hook such as iFruit Companion's renderer helper.
- PengVIn's phone app ABI has no API for adding custom rows to the title's native prompt list. The prompts are drawn on the HUD overlay in the title's prompt style and layout, and controller glyphs follow the detected pad vendor.
- Tinydroid supports only arm64-v8a native libraries. Pick a TikTok Lite package that includes arm64-v8a. It has no Google Play services, camera, microphone, sensors or root.
- Google login is unavailable because there are no Google Play services. On the Email / username tab, a username asks for the account password while an email address sends a login link to the inbox; the phone tab sends an SMS code. Accounts that only use Google or Facebook login may still be asked for another method.
- TikTok may reject Android login with error code 7, "Maximum number of attempts reached. Try again later.", even on the first try on a fresh install. It is a server-side risk check, not a local attempt counter. Tinydroid is not a Play-certified device, has no Google Play services, and reports a 512x1024, 228 dpi screen; matching **Device region** to your network and starting with fresh app data reduces mismatches but does not guarantee that TikTok allows app login.
- TikTok's identity verification during login runs in an in-app web page. If the bundled browser is missing and the computer has no Chrome/Chromium, Continue shows "No internet connection" and returns to the login page even though native TikTok requests work.
- Tinydroid allows one device per computer, so close other Tinydroid instances before opening the tile.
- The tile is upright only. Landscape video rotation is not wired to the phone rotation key.
- The first open of a new package installs the archive and does a cold start of Tinydroid and TikTok Lite, which can take several seconds while the archive unpacks. Later opens launch the installed app directly and reconnect to the warm process.
