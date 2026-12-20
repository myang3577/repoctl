#!/usr/bin/env bash
set -euo pipefail

RELEASE_SCRIPT="$(pwd)/scripts/release.sh" python3 - <<'PY'
import hashlib
import os
import pathlib
import subprocess
import tarfile
import tempfile
import unittest

SCRIPT = os.environ["RELEASE_SCRIPT"]


class ReleaseTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = pathlib.Path(self.directory.name)

    def run_script(self, *args, check=True):
        return subprocess.run(
            ["bash", SCRIPT, *args], cwd=self.root, check=check,
            capture_output=True, text=True,
        )

    def test_invalid_version_writes_no_archive(self):
        for value in ["v0.0.1", "0.0.01", "../bad", "0.0.1-rc.1"]:
            result = self.run_script("package", value, "x86_64-unknown-linux-gnu", check=False)
            self.assertNotEqual(result.returncode, 0)
            self.assertFalse((self.root / "dist").exists())

    def test_archives_and_checksums(self):
        for target in ["aarch64-apple-darwin", "x86_64-unknown-linux-gnu"]:
            name = "repoctl"
            binary = self.root / "target" / target / "release" / name
            binary.parent.mkdir(parents=True)
            binary.write_bytes(b"test binary")
            binary.chmod(0o755)
            archive = self.root / self.run_script("package", "0.0.1", target).stdout.strip()
            digest = hashlib.sha256(archive.read_bytes()).hexdigest()
            self.assertEqual(
                archive.with_name(archive.name + ".sha256").read_text(),
                f"{digest}  {archive.name}\n",
            )
            with tarfile.open(archive) as package:
                self.assertEqual(package.getnames(), [name])
                self.assertEqual(package.extractfile(name).read(), b"test binary")
                self.assertEqual(package.getmember(name).mode & 0o111, 0o111)


unittest.main()
PY
