use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::{checked, listed, staged};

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

/// The files that the tools may check.
fn discover(root: &Path) -> Result<Vec<PathBuf>, Box<dyn std::error::Error>> {
    let all = listed(root).map_err(|e| e.to_string())?;
    Ok(checked(root, &all).map_err(|e| e.to_string())?)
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
    // gitleaks scans the generated and vendored files too.
    assert_eq!(listed(root).map_err(|e| e.to_string())?.len(), 8);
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
    assert!(listed(dir.path()).is_err());
    Ok(())
}

fn staged_names(root: &Path) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    Ok(names(staged(root).map_err(|e| e.to_string())?))
}

#[test]
fn staged_lists_added_modified_and_renamed_files_only() -> TestResult {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    git(root, &["init", "-q"])?;
    git(root, &["config", "user.email", "a@b.c"])?;
    git(root, &["config", "user.name", "a"])?;
    write(root, "kept.py", "x = 1\n")?;
    write(root, "old_name.py", "y = 2\ny = 3\ny = 4\ny = 5\n")?;
    write(root, "gone.py", "z = 1\n")?;
    git(root, &["add", "."])?;
    git(root, &["commit", "-qm", "first"])?;
    write(root, "kept.py", "x = 2\n")?;
    write(root, "added.py", "")?;
    write(root, "untracked.py", "")?;
    git(root, &["mv", "old_name.py", "new_name.py"])?;
    git(root, &["rm", "-q", "gone.py"])?;
    git(root, &["add", "kept.py", "added.py"])?;
    assert_eq!(staged_names(root)?, ["added.py", "kept.py", "new_name.py"]);
    Ok(())
}

#[test]
fn staged_drops_generated_files() -> TestResult {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    git(root, &["init", "-q"])?;
    write(root, ".gitattributes", "gen.py linguist-generated\n")?;
    write(root, "gen.py", "")?;
    write(root, "plain.py", "")?;
    git(root, &["add", "."])?;
    assert_eq!(staged_names(root)?, [".gitattributes", "plain.py"]);
    Ok(())
}

#[test]
fn staged_in_a_subdirectory_gives_paths_from_the_root() -> TestResult {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    git(root, &["init", "-q"])?;
    write(root, "sub/a.py", "")?;
    git(root, &["add", "."])?;
    assert_eq!(staged_names(&root.join("sub"))?, ["sub/a.py"]);
    Ok(())
}

#[test]
fn a_staged_file_with_unstaged_changes_is_an_error() -> TestResult {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    git(root, &["init", "-q"])?;
    write(root, "a.py", "x = 1\n")?;
    write(root, "b.py", "")?;
    git(root, &["add", "."])?;
    write(root, "a.py", "x = 2\n")?;
    let error = staged(root).err().map(|fatal| fatal.to_string());
    let text = error.unwrap_or_default();
    assert!(text.contains("  a.py"), "{text}");
    assert!(!text.contains("  b.py"), "{text}");
    assert!(text.contains("git add"), "{text}");
    Ok(())
}

#[test]
fn unstaged_changes_of_a_file_that_is_not_staged_are_fine() -> TestResult {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    git(root, &["init", "-q"])?;
    git(root, &["config", "user.email", "a@b.c"])?;
    git(root, &["config", "user.name", "a"])?;
    write(root, "a.py", "x = 1\n")?;
    write(root, "b.py", "")?;
    git(root, &["add", "."])?;
    git(root, &["commit", "-qm", "first"])?;
    write(root, "a.py", "x = 2\n")?;
    write(root, "b.py", "y = 1\n")?;
    git(root, &["add", "b.py"])?;
    assert_eq!(staged_names(root)?, ["b.py"]);
    Ok(())
}
