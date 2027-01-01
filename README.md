# TikTok for PengVIn

Adds a TikTok tile to the in-game iFruit phone. The tile runs TikTok in [Tinydroid](https://github.com/zhinea/tinydroid) on the host PC and shows its 512×1024 screen on the phone. Phone presses and typed text are forwarded to Tinydroid. Tinydroid starts when the tile first opens, stays warm after the tile closes for fast reopening, and stops with its helper processes when the game exits or the idle time runs out.

The mod only writes its own data under the PengVIn mod data folder. It never reads or writes game saves, title files or title memory.

## Requirements

- PengVIn 0.3.3 or newer with phone app ABI 1.7 or newer.
- Tinydroid on a real Linux machine. Tinydroid does not start inside a VM or container.
- A TikTok APK with arm64-v8a libraries. Single APK files start fastest; `.xapk`, `.apks` and `.apkm` archives are installed by Tinydroid on first use.
- TikTok on Tinydroid 0.11.5 currently fails at startup because `http.agent` is missing ([issue #229](https://github.com/zhinea/tinydroid/issues/229), fix in [PR #250](https://github.com/zhinea/tinydroid/pull/250)). Use a Tinydroid build that includes the fix and `--serve-unix` so the mod can talk to it from PengVIn's isolated game network.

## Install

1. Build and install the mod:

   ```sh
   cargo test --workspace
   ./install-pengvin.sh
   ```

   This installs `mods/tiktok/mod.toml` and `mods/tiktok/libtiktok.so` under `$XDG_DATA_HOME/PengVIn/mods` (normally `~/.local/share/PengVIn/mods`).

2. Put the APK in the mod data folder:

   ```
   ~/.local/share/PengVIn/mods/.pengvin/data/tiktok/tiktok.apk
   ```

   A symlink works too. Accepted names: `tiktok.apk`, `tiktok.xapk`, `tiktok.apks`, `tiktok.apkm`, `tiktok.apk+`. The `TIKTOK_APK` environment variable overrides the file lookup.

3. Put Tinydroid where the mod can find it. Pick one:

   - Extract the release, rename its folder to `tinydroid`, and place it at `~/.local/share/PengVIn/mods/.pengvin/data/tiktok/tinydroid/` so `tinydroid` and `image/` are inside.
   - Place the same folder at `~/.local/share/PengVIn/mods/tiktok/tinydroid/`.
   - Put `tinydroid` on `PATH`.
   - Set `TINYDROID_BIN` to the Tinydroid executable.

4. Enable **TikTok** in PengVIn Launcher → Mods. The TikTok tile appears on the in-game phone home screen.

The mod declares `network = true`, so PengVIn shows **Uses the internet.** on the mod page. The game itself runs with its network cut; the mod starts Tinydroid through PengVIn's programs helper with network access and talks to it over a Unix socket in the mod data folder. If TikTok has no connection after installing or enabling the mod, restart PengVIn so PengVIn can start its network helper before cutting the game's network.

## Controls

The phone screen stays 512×1024, the size PengVIn gives phone apps. Tinydroid runs at 228 dpi so Android lays TikTok out as a normal 360 dp wide phone instead of the cramped 256 dp layout at 320 dpi.

The phone screen shows a touch cursor ring. The first four seconds after the screen appears show the shortcut hints, and a strip at the bottom marks swipe mode and text mode. TikTok's login screen has nothing to scroll; swipes scroll lists and the feed. While the tile is open the mod blocks game keys, so typing letters such as `M` does not open the game map or trigger other game controls; phone keys and PengVIn hotkeys still work.

Click a text field and type: typed characters go to the focused Android field whenever the tile is open. Typing switches to text mode automatically, so Backspace deletes, Enter submits, and Left/Right moves the text cursor. Tab (or gamepad Y) leaves text mode to return the arrow keys to the pointer or feed. While pointer or swipe mode is active, the arrow keys and W/A/S/D also move the phone; switch to text mode to keep them from moving the pointer or scrolling while editing.

The mouse drives the phone while the tile is open:

- Move the mouse to move the touch cursor.
- Left click taps at the cursor. Hold the left button and drag to scroll with a touch swipe.
- Wheel scrolls to the previous or next video.
- Right click is Android Back. Double right click closes the tile.
- Middle click is Android Home.

Keys and gamepad:

| Input | Pointer mode | Swipe mode | Text mode |
|---|---|---|---|
| D-pad, arrow keys | move cursor | Up / Down: previous / next video | Left / Right: move text cursor |
| Enter / A | tap at cursor | tap at cursor | Android Enter (submit) |
| X / Space | Android Back | Android Back | Space types a space |
| Tab / pad Y | enter text mode | enter text mode | leave text mode |
| B / Esc / Backspace | Android Back; press twice to close the tile | Android Back; press twice to close the tile | Android Backspace |
| Wheel | previous / next video | previous / next video | previous / next video |
| Letter keys | type into the focused field | type into the focused field | type into the focused field |

The swipe mode action is bound to F8 and the right shoulder button by default. Rebind it under PengVIn hotkeys if needed. While the tile is open, mouse input is captured by the phone so the game camera does not turn.

## Settings

- **Audio volume** (0 to 1): gain for the Tinydroid audio stream. Sound stops if the host audio stream cannot open; video keeps running.
- **Keep Tinydroid running**: keep the Tinydroid process and TikTok alive after closing the tile so reopening is instant. Turn off to stop Tinydroid every time the tile closes.
- **Idle shutdown (minutes)**: how long a closed Tinydroid process stays in memory before it is stopped while **Keep Tinydroid running** is on.

## Files and logs

- Mod data: `~/.local/share/PengVIn/mods/.pengvin/data/tiktok/`
  - `tinydroid/`: Tinydroid storage, including TikTok app data and login.
  - `tinydroid.log`: stdout and stderr of the spawned Tinydroid process.
- Mod log: `~/.local/share/PengVIn/mods/.pengvin/logs/tiktok.log`
- Settings: Pause → Settings → PengVIn → Mods → TikTok.

## Layout

- `core/`: Tinydroid wire protocol, WebSocket framing, framebuffer decode, gesture scheduler, status screens, bitmap font and tile icon. No PengVIn dependency.
  - `core/assets/tiktok_icon.rgba`: 128 px RGBA tile icon from TikTok's launcher icon.
- `pengvin/`: PhoneApp registration, input mapping, Tinydroid process lifecycle and worker thread.
- `sdk/pengvin-mod/`: vendored PengVIn native mod SDK (ABI 1.9).

## Limitations

- PengVIn's phone app ABI has no absolute touch callback, so touch is injected into Tinydroid through the cursor, mouse drag or swipe mode. True native touch needs a host touch hook such as iFruit Companion's renderer helper.
- Tinydroid supports only arm64-v8a native libraries. It has no Google Play services, camera, microphone, sensors or root.
- Google login is unavailable because there are no Google Play services. On the Email / username tab, a username asks for the account password while an email address sends a login link to the inbox; the phone tab sends an SMS code. Accounts that only use Google or Facebook login may still be asked for another method.
- Tinydroid allows one device per computer, so close other Tinydroid instances before opening the tile.
- The tile is upright only. Landscape video rotation is not wired to the phone rotation key.
- The first open does a cold start of Tinydroid and TikTok and can take several seconds. Later opens reconnect to the warm process.
