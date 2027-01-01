#!/usr/bin/env bash
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
data_home="${XDG_DATA_HOME:-$HOME/.local/share}"
mods="${PENGVIN_MODS:-$data_home/PengVIn/mods}"
apk=""
browser="auto"
chrome_version="159.0.8154.112"
chrome_url="${CHROME_FOR_TESTING_URL:-https://storage.googleapis.com/chrome-for-testing-public/${chrome_version}/linux64/chrome-linux64.zip}"

usage() {
    cat <<'EOF'
Usage: ./install.sh [options]

Installs TikTok App for PengVIn into the PengVIn mods folder.

Options:
  --apk PATH       Copy a TikTok Lite .apk/.apkm/.xapk/.apks package into the mod data folder.
  --mods DIR       PengVIn mods folder (default: $PENGVIN_MODS or ~/.local/share/PengVIn/mods).
  --no-browser     Do not download Chrome for Testing when no Chrome/Chromium is detected.
  -h, --help       Show this help.

The installer keeps existing Tinydroid app data and TikTok login sessions.
EOF
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --apk)
            [[ $# -ge 2 ]] || { echo "--apk needs a path" >&2; exit 2; }
            apk="$2"
            shift 2
            ;;
        --apk=*)
            apk="${1#*=}"
            shift
            ;;
        --mods)
            [[ $# -ge 2 ]] || { echo "--mods needs a path" >&2; exit 2; }
            mods="$2"
            shift 2
            ;;
        --mods=*)
            mods="${1#*=}"
            shift
            ;;
        --no-browser)
            browser="skip"
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            echo "Unknown option: $1" >&2
            usage >&2
            exit 2
            ;;
    esac
done

dest="$mods/tiktok"
data="$mods/.pengvin/data/tiktok"
mkdir -p "$dest/licenses" "$data"

if [[ ! -f "$here/libtiktok.so" || ! -f "$here/mod.toml" ]]; then
    echo "This installer must stay beside libtiktok.so and mod.toml." >&2
    exit 1
fi

install -m 0644 "$here/libtiktok.so" "$dest/libtiktok.so"
install -m 0644 "$here/mod.toml" "$dest/mod.toml"
install -m 0644 "$here/LICENSE" "$dest/LICENSE"
install -m 0644 "$here/THIRD-PARTY-NOTICES.md" "$dest/THIRD-PARTY-NOTICES.md"
if [[ -f "$here/README.md" ]]; then
    install -m 0644 "$here/README.md" "$dest/README.md"
fi
cp -R "$here/licenses/." "$dest/licenses/"
if [[ -f "$here/SOURCE.txt" ]]; then
    install -m 0644 "$here/SOURCE.txt" "$dest/SOURCE.txt"
fi

if [[ -x "$here/tinydroid/tinydroid" && -d "$here/tinydroid/image" ]]; then
    mkdir -p "$data/tinydroid"
    install -m 0755 "$here/tinydroid/tinydroid" "$data/tinydroid/tinydroid"
    rm -rf "$data/tinydroid/image"
    cp -R "$here/tinydroid/image" "$data/tinydroid/image"
    install -m 0644 "$here/tinydroid/LICENSE" "$data/tinydroid/LICENSE"
    install -m 0644 "$here/tinydroid/NOTICE" "$data/tinydroid/NOTICE"
    echo "Tinydroid installed: $data/tinydroid"
else
    echo "Warning: this archive has no tinydroid/ folder; the mod cannot start TikTok." >&2
fi

copy_apk() {
    local source="$1"
    if [[ ! -f "$source" ]]; then
        echo "APK not found: $source" >&2
        return 1
    fi
    local base="${source##*/}"
    local lower="${base,,}"
    local ext=""
    case "$lower" in
        *.apkm) ext="apkm" ;;
        *.xapk) ext="xapk" ;;
        *.apks) ext="apks" ;;
        *.apk+) ext="apk+" ;;
        *.apk) ext="apk" ;;
        *)
            echo "Unsupported package type: $base (use .apk, .apkm, .xapk or .apks)" >&2
            return 1
            ;;
    esac
    local name="tiktok-lite.$ext"
    if [[ "$lower" == tiktok.apk || "$lower" == tiktok.apkm || "$lower" == tiktok.xapk || "$lower" == tiktok.apks || "$lower" == "tiktok.apk+" ]]; then
        name="tiktok.$ext"
    fi
    install -m 0644 "$source" "$data/$name"
    echo "TikTok package installed: $data/$name"
}

if [[ -n "$apk" ]]; then
    copy_apk "$apk"
else
    found=""
    for name in tiktok-lite.apkm tiktok-lite.apk tiktok-lite.xapk tiktok-lite.apks tiktok-lite.apk+ tiktok.apk tiktok.apkm tiktok.xapk tiktok.apks tiktok.apk+; do
        if [[ -f "$here/$name" ]]; then
            found="$here/$name"
            break
        fi
    done
    if [[ -n "$found" ]]; then
        copy_apk "$found"
    elif compgen -G "$data/tiktok-lite.*" >/dev/null || compgen -G "$data/tiktok.*" >/dev/null; then
        echo "Using existing TikTok package in $data"
    else
        echo "Warning: no TikTok Lite package found."
        echo "Download a TikTok Lite APK/APKM, then either:"
        echo "  1. put tiktok-lite.apkm next to this installer and run ./install.sh again, or"
        echo "  2. run: ./install.sh --apk /path/to/tiktok-lite.apkm"
        echo "The mod will show a package-not-found screen until one is provided."
    fi
fi

if [[ "$browser" != "skip" ]]; then
    chrome_bin="$data/browser/chrome-linux64/chrome"
    if [[ ! -x "$chrome_bin" ]]; then
        has_system_chrome=false
        for candidate in google-chrome-stable google-chrome chrome chromium chromium-browser microsoft-edge-stable microsoft-edge brave-browser brave vivaldi-stable ungoogled-chromium; do
            if command -v "$candidate" >/dev/null 2>&1; then
                has_system_chrome=true
                break
            fi
        done
        if [[ "$has_system_chrome" == true ]]; then
            echo "System Chrome/Chromium detected; skipping Chrome for Testing download."
        elif command -v curl >/dev/null 2>&1 && command -v unzip >/dev/null 2>&1; then
            echo "Downloading Chrome for Testing ${chrome_version} for TikTok verification pages..."
            tmp="$(mktemp -d)"
            if curl -fL --retry 3 --connect-timeout 20 -o "$tmp/chrome.zip" "$chrome_url" \
                && unzip -q "$tmp/chrome.zip" -d "$tmp" \
                && [[ -x "$tmp/chrome-linux64/chrome" ]]; then
                mkdir -p "$data/browser"
                rm -rf "$data/browser/chrome-linux64"
                mv "$tmp/chrome-linux64" "$data/browser/chrome-linux64"
                mkdir -p "$data/browser/licenses"
                cp -R "$here/licenses/chrome-for-testing/." "$data/browser/licenses/" 2>/dev/null || true
                echo "Chrome for Testing installed: $data/browser/chrome-linux64/chrome"
            else
                echo "Warning: Chrome for Testing download failed." >&2
                echo "Install Chrome/Chromium or put chrome-linux64/ under $data/browser and retry." >&2
            fi
            rm -rf "$tmp"
        else
            echo "Warning: curl/unzip not available and no system Chrome/Chromium found." >&2
            echo "Login verification pages need Chrome/Chromium; install one or use --no-browser to skip." >&2
        fi
    fi
fi

echo
echo "Installed TikTok App for PengVIn to $dest"
echo "Data folder: $data"
echo "Next: enable TikTok App in PengVIn Launcher -> Mods, then restart PengVIn/game if it is running."
