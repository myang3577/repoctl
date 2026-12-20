#!/usr/bin/env bash
set -euo pipefail

CHANGES_SCRIPT="$(pwd)/scripts/ci/changes.sh" python3 - <<'PY'
import os
import pathlib
import subprocess
import tempfile
import unittest

SCRIPT = os.environ["CHANGES_SCRIPT"]


class ChangesTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = pathlib.Path(self.directory.name)
        self.git("init", "-b", "main")
        self.git("config", "user.name", "Test")
        self.git("config", "user.email", "test@example.com")
        self.write_files({"README.md": "# Init\n", "src/lib.rs": "pub fn a() {}\n"})
        self.base = self.commit("init")

    def git(self, *args):
        result = subprocess.run(
            ["git", *args],
            cwd=self.root,
            check=True,
            capture_output=True,
            text=True,
        )
        return result.stdout.strip()

    def write_files(self, files):
        for rel_path, content in files.items():
            target = self.root / rel_path
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(content)

    def commit(self, message, allow_empty=False):
        self.git("add", "-A")
        args = ["commit", "-m", message]
        if allow_empty:
            args.append("--allow-empty")
        self.git(*args)
        return self.git("rev-parse", "HEAD")

    def run_changes(self, *args, cwd=None):
        result = subprocess.run(
            ["bash", SCRIPT, *args],
            cwd=cwd or self.root,
            check=True,
            capture_output=True,
            text=True,
        )
        return result.stdout.strip()

    def test_docs_only_paths_return_docs_only(self):
        self.write_files(
            {
                "README.md": "# Updated\n",
                "crates/repoctl/README.md": "# Crate\n",
                "docs/onboarding.md": "# Guide\n",
                "docs/diagrams/flow.svg": "<svg/>\n",
                "docs/my guide.md": "# Spaces\n",
                ".agents/skills/check/SKILL.md": "# Skill\n",
                ".agents/config.json": "{}\n",
                "LICENSE": "MIT\n",
                "LICENSE-APACHE": "Apache\n",
            }
        )
        head = self.commit("docs updates")
        self.assertEqual(self.run_changes("pull_request", self.base, head), "docs-only")

    def test_source_file_returns_full(self):
        self.write_files(
            {
                "README.md": "# Updated\n",
                "src/lib.rs": "pub fn b() {}\n",
            }
        )
        head = self.commit("source and docs")
        self.assertEqual(self.run_changes("pull_request", self.base, head), "full")

    def test_rename_source_to_markdown_returns_full(self):
        (self.root / "src/lib.rs").rename(self.root / "docs_moved.md")
        head = self.commit("rename source to md")
        self.assertEqual(self.run_changes("pull_request", self.base, head), "full")

    def test_nested_license_path_returns_full(self):
        self.write_files({"LICENSE/code.rs": "fn main() {}\n"})
        head = self.commit("license dir")
        self.assertEqual(self.run_changes("pull_request", self.base, head), "full")

    def test_new_top_level_folder_returns_full(self):
        self.write_files({"new-folder/file.txt": "hello\n"})
        head = self.commit("new folder")
        self.assertEqual(self.run_changes("pull_request", self.base, head), "full")

    def test_empty_diff_returns_full(self):
        head = self.commit("empty", allow_empty=True)
        self.assertEqual(self.run_changes("pull_request", self.base, head), "full")
        self.assertEqual(self.run_changes("pull_request", self.base, self.base), "full")

    def test_diff_failure_returns_full(self):
        self.assertEqual(
            self.run_changes("pull_request", self.base, "deadbeef" * 5),
            "full",
        )
        self.assertEqual(self.run_changes("pull_request", "", self.base), "full")
        self.assertEqual(self.run_changes("pull_request", self.base, ""), "full")
        self.assertEqual(self.run_changes("pull_request", "-n", self.base), "full")
        with tempfile.TemporaryDirectory() as non_git:
            self.assertEqual(
                self.run_changes("pull_request", self.base, self.base, cwd=non_git),
                "full",
            )
        self.git("checkout", "--orphan", "unrelated")
        self.git("rm", "-rf", ".")
        self.write_files({"README.md": "# Orphan\n"})
        orphan = self.commit("orphan")
        self.assertEqual(self.run_changes("pull_request", self.base, orphan), "full")

    def test_three_dot_diff_ignores_later_base_commits(self):
        self.git("checkout", "-b", "pr-branch")
        self.write_files({"README.md": "# PR docs\n"})
        head = self.commit("pr docs")
        self.git("checkout", "main")
        self.write_files({"src/lib.rs": "pub fn moved_main() {}\n"})
        new_base = self.commit("main source change")
        self.assertEqual(self.run_changes("pull_request", new_base, head), "docs-only")

    def test_non_pull_request_events_return_full(self):
        self.write_files({"README.md": "# Only docs\n"})
        head = self.commit("docs only")
        for event in ["push", "workflow_call", "workflow_dispatch", ""]:
            self.assertEqual(self.run_changes(event, self.base, head), "full")


unittest.main()
PY
