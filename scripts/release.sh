#!/usr/bin/env bash
# Keep release versioning and packaging the same in CI and local releases.
set -euo pipefail

PYTHON=python3
if ! "$PYTHON" --version >/dev/null 2>&1; then
  PYTHON=python
fi

"$PYTHON" - "$@" <<'PY'
import hashlib
import pathlib
import re
import subprocess
import sys
import tarfile
import zipfile

if len(sys.argv) < 2:
    raise SystemExit("expected a release command")
command, *args = sys.argv[1:]
version_pattern = r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)"


def version(value):
    if not re.fullmatch(version_pattern, value):
        raise SystemExit(f"invalid release version: {value}")
    return value


if command == "next-version" and not args:
    tags = subprocess.check_output(["git", "tag", "--list"], text=True).splitlines()
    versions = [
        tuple(map(int, match.groups()))
        for tag in tags
        if (match := re.fullmatch("v" + version_pattern, tag))
    ]
    major, minor, patch = max(versions, default=(0, 0, 0))
    print(f"{major}.{minor}.{patch + 1}")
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
    windows = target.endswith("-windows-msvc")
    binary_name = "repoctl.exe" if windows else "repoctl"
    binary = pathlib.Path("target") / target / "release" / binary_name
    output = pathlib.Path("dist")
    output.mkdir(exist_ok=True)
    archive = output / f"repoctl-v{release_version}-{target}"
    if windows:
        archive = archive.with_name(archive.name + ".zip")
        with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED) as package:
            package.write(binary, binary_name)
    else:
        archive = archive.with_name(archive.name + ".tar.gz")
        with tarfile.open(archive, "w:gz") as package:
            def executable(info):
                info.mode = 0o755
                return info

            package.add(binary, arcname=binary_name, filter=executable)
    with archive.open("rb") as source:
        checksum = hashlib.file_digest(source, "sha256").hexdigest()
    archive.with_name(archive.name + ".sha256").write_text(f"{checksum}  {archive.name}\n")
    print(archive)
else:
    raise SystemExit("usage: bash scripts/release.sh next-version | set-version VERSION | package VERSION TARGET")
PY
