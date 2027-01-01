# TikTok for PengVIn

Adds a TikTok tile to the in-game iFruit phone. The tile runs TikTok in [Tinydroid](https://github.com/zhinea/tinydroid) on the host PC and shows its 512×1024 screen on the phone. Phone presses and typed text are forwarded to Tinydroid. Tinydroid starts when the tile first opens, stays warm after the tile closes for fast reopening, and stops with its helper processes when the game exits or the idle time runs out.

The mod only writes its own data under the PengVIn mod data folder. It never reads or writes game saves, title files or title memory.

## Requirements

- PengVIn 0.3.3 or newer with phone app ABI 1.7 or newer.
- Tinydroid on a real Linux machine. Tinydroid does not start inside a VM or container.
- A TikTok APK with arm64-v8a libraries. Single APK files start fastest; `.xapk`, `.apks` and `.apkm` archives are installed by Tinydroid on first use.
- TikTok on Tinydroid 0.11.5 currently fails at startup because `http.agent` is missing ([issue #229](https://github.com/zhinea/tinydroid/issues/229), fix in [PR #250](https://github.com/zhinea/tinydroid/pull/250)). Use a Tinydroid build that includes the fix.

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

## Controls

The phone screen shows a crosshair touch cursor in pointer mode. Pressing Enter or A taps at the cursor. A strip at the bottom marks swipe mode and text mode.

| Input | Pointer mode | Swipe mode | Text mode |
|---|---|---|---|
| D-pad, arrow keys | move cursor | Up / Down: previous / next video | Left / Right: move text cursor |
| Enter / A | tap at cursor | tap at cursor | Android Enter (submit) |
| X / Space | Android Back | Android Back | Space types a space |
| Y / Tab | enter text mode | enter text mode | leave text mode |
| B / Esc / Backspace | close the tile | close the tile | Android Backspace |
| Wheel | previous / next video | previous / next video | ignored |
| Letter keys | none | none | type into the focused field |

The swipe mode action is bound to F8 and the right shoulder button by default. Rebind it under PengVIn hotkeys if needed.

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
- `pengvin/`: PhoneApp registration, input mapping, Tinydroid process lifecycle and worker thread.
- `sdk/pengvin-mod/`: vendored PengVIn native mod SDK (ABI 1.9).

## Limitations

- Tinydroid supports only arm64-v8a native libraries. It has no Google Play services, camera, microphone, sensors or root.
- Google login is unavailable. Email and password login may be limited by TikTok risk checks.
- Tinydroid allows one device per computer, so close other Tinydroid instances before opening the tile.
- The tile is upright only. Landscape video rotation is not wired to the phone rotation key.
- The first open does a cold start of Tinydroid and TikTok and can take several seconds. Later opens reconnect to the warm process.
