#!/usr/bin/env bash
# Package a release archive the same way in CI and in a manual release.
#
# release-please sets the version in crates/repoctl/Cargo.toml and Cargo.lock, and creates a
# draft GitHub Release with its tag. If GitHub Actions cannot run, run the release-please CLI
# (`npx release-please release-pr` and, after the merge, `npx release-please github-release`,
# both with `--repo-url myang3577/repoctl --token "$(gh auth token)"`). Then build the draft
# release in a clean worktree of its tag, with a gh login that can write repository contents:
#   mise install && mise exec -- task check
#   tag=v<version>
# Build on macOS. The Linux targets need cargo-zigbuild and `rustup target add <target>`:
#   mise exec -- cargo build --locked --release --package repoctl --target <apple target>
#   mise exec zig@0.14 -- cargo zigbuild --locked --release --package repoctl \
#     --target <linux target>.2.28
#   bash scripts/release.sh package "${tag#v}" <target>   # for each of the four targets
#   (cd dist && shasum -a 256 --check ./*.sha256)
#   gh release upload "$tag" dist/* --clobber
#   gh release edit "$tag" --draft=false --latest
# Do not run it while the release workflow runs, and never replace the assets of a published
# release.
set -euo pipefail

python3 - "$@" <<'PY'
import hashlib
import pathlib
import re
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


if command == "package" and len(args) == 2:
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
    raise SystemExit("usage: bash scripts/release.sh package VERSION TARGET")
PY
