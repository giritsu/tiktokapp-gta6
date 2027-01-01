#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
out=""
version=""
tinydroid="${TINYDROID_DIR:-}"
source_url="${SOURCE_URL:-}"
chrome_version="159.0.8154.112"

usage() {
    cat <<'EOF'
Usage: scripts/package-release.sh VERSION OUTPUT_DIR [--tinydroid DIR]

Builds a release archive from target/release/libtiktok.so plus the license bundle.
--tinydroid DIR  Patched Tinydroid folder containing tinydroid, image/, LICENSE and NOTICE.
EOF
}

if [[ $# -lt 2 ]]; then
    usage >&2
    exit 2
fi
version="$1"
out="$2"
shift 2
while [[ $# -gt 0 ]]; do
    case "$1" in
        --tinydroid)
            [[ $# -ge 2 ]] || { echo "--tinydroid needs a directory" >&2; exit 2; }
            tinydroid="$2"
            shift 2
            ;;
        --tinydroid=*)
            tinydroid="${1#*=}"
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

if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+([-+][0-9A-Za-z.-]+)?$ ]]; then
    echo "Invalid version: $version" >&2
    exit 2
fi

mod_version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/pengvin/mod.toml" | head -1)"
if [[ "$mod_version" != "$version" ]]; then
    echo "pengvin/mod.toml version is '$mod_version', expected '$version'. Run scripts/set-version.py first." >&2
    exit 1
fi

binary="$root/target/release/libtiktok.so"
if [[ ! -f "$binary" ]]; then
    echo "Missing $binary. Run cargo build --release -p tiktok-pengvin first." >&2
    exit 1
fi

if [[ -z "$tinydroid" ]]; then
    tinydroid="$HOME/.local/share/PengVIn/mods/tiktok/tinydroid"
fi
if [[ ! -x "$tinydroid/tinydroid" || ! -d "$tinydroid/image" || ! -f "$tinydroid/LICENSE" || ! -f "$tinydroid/NOTICE" ]]; then
    echo "Tinydroid bundle folder is incomplete: $tinydroid" >&2
    echo "Pass --tinydroid DIR with tinydroid, image/, LICENSE and NOTICE." >&2
    exit 1
fi
if [[ -z "$source_url" ]]; then
    remote="$(git -C "$root" config --get remote.origin.url 2>/dev/null || true)"
    if [[ "$remote" =~ github\.com[:/]([^/]+/[^/.]+)(\.git)?$ ]]; then
        source_url="https://github.com/${BASH_REMATCH[1]}/tree/v${version}"
    else
        source_url="source repository at tag v${version}"
    fi
fi

stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
name="tiktok-app-${version}-linux-x64"
dir="$stage/$name"

mkdir -p "$dir/licenses" "$dir/tinydroid"
install -m 0644 "$binary" "$dir/libtiktok.so"
install -m 0644 "$root/pengvin/mod.toml" "$dir/mod.toml"
install -m 0644 "$root/README.md" "$dir/README.md"
install -m 0644 "$root/LICENSE" "$dir/LICENSE"
install -m 0644 "$root/THIRD-PARTY-NOTICES.md" "$dir/THIRD-PARTY-NOTICES.md"
install -m 0755 "$root/packaging/install.sh" "$dir/install.sh"
cp -R "$root/licenses/." "$dir/licenses/"
install -m 0644 "$root/sdk/pengvin-mod/LICENSE" "$dir/licenses/pengvin-mod-MIT.txt"
if [[ -d "$root/preview" ]]; then
    cp -R "$root/preview" "$dir/preview"
fi

cat > "$dir/SOURCE.txt" <<EOF
TikTok App for PengVIn v${version}
Author: giritsu
Source code for this GPL-3.0-or-later release:
${source_url}

Bundled third-party components and licenses are listed in THIRD-PARTY-NOTICES.md and licenses/.
Chrome for Testing version referenced by install.sh: ${chrome_version}
EOF

# Tinydroid's data storage lives beside the binary when the mod runs, so only ship program files.
install -m 0755 "$tinydroid/tinydroid" "$dir/tinydroid/tinydroid"
rm -rf "$dir/tinydroid/image"
cp -R "$tinydroid/image" "$dir/tinydroid/image"
install -m 0644 "$tinydroid/LICENSE" "$dir/tinydroid/LICENSE"
install -m 0644 "$tinydroid/NOTICE" "$dir/tinydroid/NOTICE"
if [[ -f "$root/licenses/tinydroid/SOURCE.md" ]]; then
    install -m 0644 "$root/licenses/tinydroid/SOURCE.md" "$dir/tinydroid/SOURCE.md"
fi

mkdir -p "$out"
archive="$out/$name.tar.gz"
tar -C "$stage" -czf "$archive" "$name"
(
    cd "$out"
    sha256sum "$name.tar.gz" > SHA256SUMS
)
echo "Created $archive"
echo "Created $out/SHA256SUMS"
