#!/usr/bin/env python3
"""Set the workspace and PengVIn mod manifest release version."""

from __future__ import annotations

import re
import sys
from pathlib import Path

SEMVER = re.compile(r"^[0-9]+\.[0-9]+\.[0-9]+(?:[-+][0-9A-Za-z.-]+)?$")


def main() -> int:
    if len(sys.argv) != 2:
        print(f"usage: {sys.argv[0]} VERSION", file=sys.stderr)
        return 2
    version = sys.argv[1]
    if not SEMVER.fullmatch(version):
        print(f"invalid version: {version!r} (expected semver like 0.2.0)", file=sys.stderr)
        return 2

    root = Path(__file__).resolve().parent.parent
    cargo = root / "Cargo.toml"
    cargo_text = cargo.read_text()
    updated_cargo, cargo_count = re.subn(
        r'(?m)^(\[workspace\.package\]\s*\n(?:[^\[]*?\n)?version\s*=\s*")[^"]*(")',
        rf"\g<1>{version}\g<2>",
        cargo_text,
    )
    if cargo_count != 1:
        print(f"could not find [workspace.package] version in {cargo}", file=sys.stderr)
        return 1
    cargo.write_text(updated_cargo)

    manifest = root / "pengvin" / "mod.toml"
    manifest_text = manifest.read_text()
    updated_manifest, manifest_count = re.subn(
        r'(?m)^version\s*=\s*"[^"]*"',
        f'version = "{version}"',
        manifest_text,
        count=1,
    )
    if manifest_count != 1:
        print(f"could not find version in {manifest}", file=sys.stderr)
        return 1
    manifest.write_text(updated_manifest)
    print(f"set version {version}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
