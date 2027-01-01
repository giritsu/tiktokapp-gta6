# Third-party notices

TikTok App for PengVIn is distributed under the GNU General Public License v3.0 or later
(`LICENSE`). Release archives also contain or download software from other projects. Their
licenses and required notices are listed here and in `licenses/`.

## PengVIn Mod SDK (`sdk/pengvin-mod`)

The vendored PengVIn native mod SDK is licensed under the MIT License. The full text is in
`sdk/pengvin-mod/LICENSE` and copied to `licenses/pengvin-mod-MIT.txt` in release archives.

Copyright (c) 2026 PengVIn contributors.

## Tinydroid (`tinydroid/` in release bundles)

Release bundles include a patched Linux x64 build of Tinydroid based on version 0.11.5 from
<https://github.com/zhinea/tinydroid>. Tinydroid and the patched build are licensed under the
PolyForm Noncommercial License 1.0.0. Full text: `licenses/tinydroid/LICENSE`.

Required notice lines carried with the software:

```text
Required Notice: Copyright The Tinydroid Authors (https://github.com/zhinea/tinydroid)
Required Notice: Tinydroid is free for noncommercial use. Business use needs a paid license: fadla@biome.id
```

The `tinydroid/` folder includes `LICENSE` and `NOTICE`. `NOTICE` lists the libraries, Android
image components and other third-party works included in Tinydroid and their own licenses. Those
components remain under their own licenses regardless of the PolyForm terms. See
`licenses/tinydroid/SOURCE.md` for the upstream base and the local patch summary.

Tinydroid's PolyForm Noncommercial license applies to Tinydroid itself. It is aggregated in the
release archive beside the GPL-3.0-or-later mod as a separate program; it is not relicensed under
the GPL.

## Chrome for Testing (downloaded by the installer, not bundled)

The release archive does not contain Chrome for Testing. If no system Chrome/Chromium is found and
the user does not pass `--no-browser`, `install.sh` downloads Chrome for Testing 159.0.8154.112
directly from Google's official Chrome for Testing storage:

<https://storage.googleapis.com/chrome-for-testing-public/159.0.8154.112/linux64/chrome-linux64.zip>

Chrome for Testing is subject to Google's terms and to the open-source licenses of Chromium and
its third-party components. The Chromium license text is included in
`licenses/chrome-for-testing/LICENSE`; see `licenses/chrome-for-testing/NOTICE.md`. The downloaded
Chrome folder also contains its own `ABOUT` file and `WidevineCdm/LICENSE`.

## TikTok Lite APK (not included)

TikTok and TikTok Lite are trademarks of their respective owners. The TikTok Lite APK/APKM is not
included in this repository or release bundles. Users obtain the package themselves and pass it
to the installer with `--apk` or place it beside the installer. This project is not affiliated with
or endorsed by TikTok, ByteDance, Rockstar Games, or Take-Two Interactive.

## Game files

This mod does not include, read, or modify game data, saves, title files, or title memory.
