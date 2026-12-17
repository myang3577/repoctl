#!/usr/bin/env bash
# Keep release versioning and packaging the same in CI and local releases.
#
# A manual release, when hosted CI is unavailable. Use a clean worktree of the main commit
# and a gh login with write access to the repository contents.
#   mise install && mise exec -- task check
#   git fetch origin main --tags
#   version=$(bash scripts/release.sh next-version); sha=$(git rev-parse HEAD)
#   bash scripts/release.sh set-version "$version"
# Build on macOS. The Linux targets need cargo-zigbuild and `rustup target add <target>`:
#   mise exec -- cargo build --locked --release --package repoctl --target <apple target>
#   mise exec zig@0.14 -- cargo zigbuild --locked --release --package repoctl \
#     --target <linux target>.2.28
#   bash scripts/release.sh package "$version" <target>   # for each of the four targets
#   (cd dist && shasum -a 256 --check ./*.sha256)
#   gh release create "v$version" dist/* --target "$sha" --title "v$version" \
#     --generate-notes --draft
#   gh release edit "v$version" --draft=false --latest
# If the upload or the publication fails, inspect the draft, and finish or delete it before
# you try again. After the release, discard the version changes in the manifest and lockfile.
set -euo pipefail

python3 - "$@" <<'PY'
import hashlib
import pathlib
import re
import subprocess
import sys
import tarfile

if len(sys.argv) < 2:
    raise SystemExit("expected a release command")
command, *args = sys.argv[1:]
version_pattern = r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)"


def version(value):
    if not re.fullmatch(version_pattern, value):
        raise SystemExit(f"invalid release version: {value}")
    return value


if command == "next-version" and not args:
    count = int(subprocess.check_output(["git", "rev-list", "--count", "HEAD"], text=True).strip())
    print(f"0.0.{count}")
elif command == "set-version" and len(args) == 1:
    release_version = version(args[0])
    paths = [pathlib.Path("crates/repoctl/Cargo.toml"), pathlib.Path("Cargo.lock")]
    updates = []
    for path in paths:
        text = path.read_text()
        updated, count = re.subn(
            r'(name = "repoctl"\nversion = ")[^"]+("\n)',
            rf"\g<1>{release_version}\2",
            text,
        )
        if count != 1:
            raise SystemExit(f"expected one repoctl package in {path}, found {count}")
        updates.append(updated)
    for path, text in zip(paths, updates, strict=True):
        path.write_text(text)
elif command == "package" and len(args) == 2:
    release_version, target = version(args[0]), args[1]
    binary_name = "repoctl"
    binary = pathlib.Path("target") / target / "release" / binary_name
    output = pathlib.Path("dist")
    output.mkdir(exist_ok=True)
    archive = output / f"repoctl-v{release_version}-{target}.tar.gz"
    with tarfile.open(archive, "w:gz") as package:
        package.add(binary, arcname=binary_name)
    with archive.open("rb") as source:
        checksum = hashlib.file_digest(source, "sha256").hexdigest()
    archive.with_name(archive.name + ".sha256").write_text(f"{checksum}  {archive.name}\n")
    print(archive)
else:
    raise SystemExit("usage: bash scripts/release.sh next-version | set-version VERSION | package VERSION TARGET")
PY
