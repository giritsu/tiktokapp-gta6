#!/usr/bin/env bash
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
data_home="${XDG_DATA_HOME:-$HOME/.local/share}"
mods="${PENGVIN_MODS:-$data_home/PengVIn/mods}"

(cd "$here" && cargo build --release -p tiktok-pengvin)

dest="$mods/tiktok"
data="$mods/.pengvin/data/tiktok"
mkdir -p "$dest" "$data"
install -m 0644 "$here/pengvin/mod.toml" "$dest/mod.toml"
install -m 0644 "$here/target/release/libtiktok.so" "$dest/libtiktok.so"

echo "Installed to $dest"
echo "Enable TikTok Lite in PengVIn Launcher -> Mods."
echo "Put the TikTok Lite APKM at: $data/tiktok-lite.apkm"
echo "Put Tinydroid at:            $data/tinydroid/tinydroid (image/ beside it)"
