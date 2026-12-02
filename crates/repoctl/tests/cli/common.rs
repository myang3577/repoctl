//! Helpers for the tests: temporary repositories and the repoctl binary.

use std::collections::HashMap;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::{Arc, Mutex, OnceLock};

pub(crate) type TestResult = Result<(), Box<dyn Error>>;

/// The Rust pin that the `Project` tools need. It is the pin of this repository.
pub(crate) const RUST_PIN: &str = "[tools]\nrust = { version = \"1.99.1\", profile = \"minimal\", \
                                   components = \"clippy,rustfmt\" }\n";

pub(crate) fn git(root: &Path, args: &[&str]) -> TestResult {
    assert!(
        Command::new("git")
            .args(args)
            .current_dir(root)
            .status()?
            .success(),
        "git {args:?}"
    );
    Ok(())
}

/// Commits all files.
pub(crate) fn commit_all(root: &Path) -> TestResult {
    git(root, &["add", "."])?;
    git(
        root,
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "commit",
            "-q",
            "-m",
            "a",
        ],
    )
}

/// Writes `files` to the directory, with their parent directories.
pub(crate) fn write(root: &Path, files: &[(&str, &str)]) -> TestResult {
    for (name, text) in files {
        let path = root.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, text)?;
    }
    Ok(())
}

/// A new Git repository with `files`.
pub(crate) fn repository(files: &[(&str, &str)]) -> Result<tempfile::TempDir, Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    git(dir.path(), &["init", "-q"])?;
    write(dir.path(), files)?;
    Ok(dir)
}

/// Runs repoctl. The temporary directory is a trusted path of mise, because a `mise.toml`
/// that mise does not trust makes `mise ls` fail.
pub(crate) fn repoctl(root: &Path, args: &[&str]) -> std::io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_repoctl"))
        .args(args)
        .current_dir(root)
        .env("MISE_TRUSTED_CONFIG_PATHS", std::env::temp_dir())
        .output()
}

pub(crate) fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace("\r\n", "\n")
}

/// The exit status and the stdout of `repoctl check`.
pub(crate) fn check(root: &Path) -> Result<(Option<i32>, String), Box<dyn Error>> {
    let output = repoctl(root, &["check"])?;
    Ok((output.status.code(), text(&output.stdout)))
}

/// The exit status and the stdout of `repoctl fix`, which ends with the final check.
pub(crate) fn fix_output(root: &Path) -> Result<(Option<i32>, String), Box<dyn Error>> {
    let output = repoctl(root, &["fix"])?;
    Ok((output.status.code(), text(&output.stdout)))
}

/// Runs `repoctl check`, asserts exit status 2, and returns the text of stderr.
pub(crate) fn check_cannot_run(root: &Path) -> Result<String, Box<dyn Error>> {
    let output = repoctl(root, &["check"])?;
    assert_eq!(output.status.code(), Some(2));
    Ok(text(&output.stderr))
}

/// Runs `repoctl fix` and asserts that it passes.
pub(crate) fn fixed(root: &Path) -> TestResult {
    let output = repoctl(root, &["fix"])?;
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}{}",
        text(&output.stdout),
        text(&output.stderr)
    );
    Ok(())
}

/// Symlinks directory `source` at `target`.
pub(crate) fn link_dir(source: &Path, target: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(source, target)
}

/// Recursively copies `from` into `to`, skipping entries named `skip_name` when set.
pub(crate) fn copy_tree(from: &Path, to: &Path, skip_name: Option<&str>) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        if skip_name.is_some_and(|skip| name == skip) {
            continue;
        }
        let target = to.join(name);
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target, skip_name)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

type SettledSlot = Arc<OnceLock<Result<tempfile::TempDir, String>>>;
type SettledMap = HashMap<Vec<(String, String)>, SettledSlot>;

static SETTLED_CACHE: OnceLock<Mutex<SettledMap>> = OnceLock::new();
static NPM_LOCK: Mutex<()> = Mutex::new(());

/// Initializes `slot` with a settled repository once, then copies it into a fresh directory.
pub(crate) fn clone_settled(
    slot: &OnceLock<Result<tempfile::TempDir, String>>,
    skip_name: Option<&str>,
    build: impl FnOnce() -> Result<tempfile::TempDir, Box<dyn Error>>,
) -> Result<tempfile::TempDir, Box<dyn Error>> {
    let template = slot.get_or_init(|| {
        let dir = build().map_err(|error| error.to_string())?;
        fixed(dir.path()).map_err(|error| error.to_string())?;
        Ok(dir)
    });
    let source = match template {
        Ok(dir) => dir.path(),
        Err(error) => return Err(error.clone().into()),
    };
    let copy = tempfile::tempdir()?;
    copy_tree(source, copy.path(), skip_name)?;
    Ok(copy)
}

/// A repository with `files`, where `repoctl fix` has written the generated files. The
/// `files` must be clean, so that the fix changes nothing else. Identical inputs reuse a
/// settled template directory copied into a fresh temporary directory.
pub(crate) fn settled(files: &[(&str, &str)]) -> Result<tempfile::TempDir, Box<dyn Error>> {
    let key: Vec<(String, String)> = files
        .iter()
        .map(|(name, text)| ((*name).to_owned(), (*text).to_owned()))
        .collect();
    let slot = {
        let mut cache = SETTLED_CACHE
            .get_or_init(|| Mutex::new(HashMap::new()))
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Arc::clone(
            cache
                .entry(key)
                .or_insert_with(|| Arc::new(OnceLock::new())),
        )
    };
    clone_settled(&slot, None, || repository(files))
}

/// Runs `npm install` with the pinned node in `directory`. Serialized across test threads so
/// parallel installs do not contend on npm's shared cache lockfiles.
pub(crate) fn npm_install(directory: &Path) -> TestResult {
    let _guard = NPM_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let status = Command::new("mise")
        .args(["x", "--", "npm", "install", "--no-audit", "--no-fund"])
        .current_dir(directory)
        .env("MISE_TRUSTED_CONFIG_PATHS", directory)
        .status()?;
    assert!(status.success(), "npm install");
    Ok(())
}

/// Installs `manifest` once into `target/test-npm-cache/<cache_name>` and reuses its
/// `node_modules` across both `cargo test` and `cargo llvm-cov` runs.
pub(crate) fn cached_npm_packages(
    slot: &'static OnceLock<Result<PathBuf, String>>,
    cache_name: &str,
    manifest: &str,
) -> Result<&'static Path, Box<dyn Error>> {
    let result = slot.get_or_init(|| {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-npm-cache")
            .join(cache_name);
        if !dir.join("node_modules/.package-lock.json").exists()
            || !dir.join("node_modules/.bin").exists()
        {
            let _ = fs::remove_dir_all(&dir);
            write(
                &dir,
                &[
                    ("mise.toml", "[tools]\nnode = \"26.13.1\"\n"),
                    ("package.json", manifest),
                ],
            )
            .map_err(|error| error.to_string())?;
            npm_install(&dir).map_err(|error| error.to_string())?;
        }
        Ok(dir)
    });
    match result {
        Ok(path) => Ok(path),
        Err(error) => Err(error.clone().into()),
    }
}
