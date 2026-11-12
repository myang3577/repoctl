use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::discover;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn git(root: &Path, args: &[&str]) -> TestResult {
    let status = Command::new("git").args(args).current_dir(root).status()?;
    assert!(status.success(), "git {args:?}");
    Ok(())
}

fn write(root: &Path, name: &str, text: &str) -> TestResult {
    let path = root.join(name);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, text)?;
    Ok(())
}

fn names(files: Vec<PathBuf>) -> Vec<String> {
    files
        .into_iter()
        .map(|file| file.to_string_lossy().replace('\\', "/"))
        .collect()
}

#[test]
fn lists_tracked_and_untracked_files_without_ignored_and_deleted_files() -> TestResult {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    git(root, &["init", "-q"])?;
    write(root, ".gitignore", "ignored.py\n")?;
    write(root, "tracked.py", "")?;
    write(root, "deleted.py", "")?;
    write(root, "sub/inner.py", "")?;
    git(root, &["add", "."])?;
    fs::remove_file(root.join("deleted.py"))?;
    write(root, "untracked.py", "")?;
    write(root, "ignored.py", "")?;
    assert_eq!(
        names(discover(root)?),
        [".gitignore", "sub/inner.py", "tracked.py", "untracked.py"]
    );
    Ok(())
}

#[test]
fn drops_generated_and_vendored_files() -> TestResult {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    git(root, &["init", "-q"])?;
    write(
        root,
        ".gitattributes",
        "gen.py linguist-generated\n\
         vendor/** linguist-vendored\n\
         off.py linguist-generated=false\n\
         unset.py -linguist-generated\n\
         maybe.py linguist-generated=maybe\n\
         on.py linguist-vendored=true\n",
    )?;
    for name in [
        "gen.py",
        "vendor/a.py",
        "off.py",
        "unset.py",
        "maybe.py",
        "on.py",
        "plain.py",
    ] {
        write(root, name, "")?;
    }
    assert_eq!(
        names(discover(root)?),
        [
            ".gitattributes",
            "maybe.py",
            "off.py",
            "plain.py",
            "unset.py"
        ]
    );
    Ok(())
}

#[test]
fn handles_many_files() -> TestResult {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    git(root, &["init", "-q"])?;
    for index in 0..3000 {
        write(root, &format!("a_long_directory_name_{index}/file.py"), "")?;
    }
    assert_eq!(discover(root)?.len(), 3000);
    Ok(())
}

#[test]
fn outside_a_repository_is_an_error() -> TestResult {
    let dir = tempfile::tempdir()?;
    assert!(discover(dir.path()).is_err());
    Ok(())
}
