#!/usr/bin/env bash
set -euo pipefail

PYTHON=python3
if ! "$PYTHON" --version >/dev/null 2>&1; then
  PYTHON=python
fi

RELEASE_SCRIPT="$(pwd)/scripts/release.sh" "$PYTHON" - <<'PY'
import hashlib
import os
import pathlib
import subprocess
import tarfile
import tempfile
import unittest
import zipfile

SCRIPT = os.environ["RELEASE_SCRIPT"]


class ReleaseTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = pathlib.Path(self.directory.name)
        subprocess.run(["git", "init", "--quiet", str(self.root)], check=True)
        # Tags need a commit, but the tests must not use the developer's identity.
        subprocess.run(
            ["git", "-c", "user.name=Test", "-c", "user.email=test@example.com",
             "commit", "--quiet", "--allow-empty", "--no-verify", "-m", "test"],
            cwd=self.root, check=True,
        )

    def run_script(self, *args, check=True):
        return subprocess.run(
            ["bash", SCRIPT, *args], cwd=self.root, check=check,
            capture_output=True, text=True,
        )

    def test_first_version(self):
        self.assertEqual(self.run_script("next-version").stdout.strip(), "0.0.1")

    def test_numeric_versions_and_non_release_tags(self):
        for tag in ["v0.0.9", "v0.0.10", "v0.0.11-rc.1", "other", "v00.2.0"]:
            subprocess.run(["git", "tag", tag], cwd=self.root, check=True)
        self.assertEqual(self.run_script("next-version").stdout.strip(), "0.0.11")
        subprocess.run(["git", "tag", "v1.2.3"], cwd=self.root, check=True)
        self.assertEqual(self.run_script("next-version").stdout.strip(), "1.2.4")

    def manifests(self, lock_name="repoctl"):
        manifest = self.root / "crates/repoctl/Cargo.toml"
        manifest.parent.mkdir(parents=True)
        manifest.write_text('[package]\nname = "repoctl"\nversion = "0.1.0"\n')
        lock = self.root / "Cargo.lock"
        lock.write_text(
            f'[[package]]\nname = "{lock_name}"\nversion = "0.1.0"\n'
            '\n[[package]]\nname = "structlint"\nversion = "0.1.0"\n'
        )
        return manifest, lock

    def test_stamp_only_repoctl(self):
        manifest, lock = self.manifests()
        self.run_script("set-version", "0.0.1")
        self.assertIn('version = "0.0.1"', manifest.read_text())
        self.assertIn('name = "repoctl"\nversion = "0.0.1"', lock.read_text())
        self.assertIn('name = "structlint"\nversion = "0.1.0"', lock.read_text())

    def test_invalid_version_does_not_modify_files(self):
        manifest, lock = self.manifests()
        before = manifest.read_bytes(), lock.read_bytes()
        for value in ["v0.0.1", "0.0.01", "../bad", "0.0.1-rc.1"]:
            self.assertNotEqual(self.run_script("set-version", value, check=False).returncode, 0)
            self.assertEqual(before, (manifest.read_bytes(), lock.read_bytes()))

    def test_missing_package_does_not_partially_stamp(self):
        manifest, _ = self.manifests(lock_name="other")
        before = manifest.read_bytes()
        self.assertNotEqual(self.run_script("set-version", "0.0.1", check=False).returncode, 0)
        self.assertEqual(before, manifest.read_bytes())

    def test_archives_and_checksums(self):
        for target in ["aarch64-apple-darwin", "x86_64-pc-windows-msvc"]:
            windows = target.endswith("windows-msvc")
            name = "repoctl.exe" if windows else "repoctl"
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
            if windows:
                with zipfile.ZipFile(archive) as package:
                    self.assertEqual(package.namelist(), [name])
                    self.assertEqual(package.read(name), b"test binary")
            else:
                with tarfile.open(archive) as package:
                    self.assertEqual(package.getnames(), [name])
                    self.assertEqual(package.extractfile(name).read(), b"test binary")
                    self.assertEqual(package.getmember(name).mode & 0o111, 0o111)


unittest.main()
PY
