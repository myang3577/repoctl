use std::fs;
use std::path::Path;

use structlint::Rule;

use super::TestResult;

pub(super) fn touch(directory: &Path, names: &[String]) -> TestResult {
    for name in names {
        let path = directory.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, "x = 1\n")?;
    }
    Ok(())
}

pub(super) fn numbered(prefix: &str, count: usize, suffix: &str) -> Vec<String> {
    (0..count).map(|i| format!("{prefix}{i}{suffix}")).collect()
}

pub(super) fn directory_rules(
    root: &Path,
) -> Result<Vec<(Rule, String)>, Box<dyn std::error::Error>> {
    let diagnostics = structlint::check_paths(&[root.to_path_buf()])?;
    Ok(diagnostics
        .into_iter()
        .map(|diagnostic| {
            let path = diagnostic
                .path
                .strip_prefix(root)
                .unwrap_or(&diagnostic.path);
            (diagnostic.rule, path.display().to_string())
        })
        .collect())
}

#[test]
fn fifteen_entries_pass() -> TestResult {
    let root = tempfile::tempdir()?;
    touch(root.path(), &numbered("m", 15, ".py"))?;
    assert_eq!(directory_rules(root.path())?, []);
    Ok(())
}

#[test]
fn sixteen_entries_fail() -> TestResult {
    let root = tempfile::tempdir()?;
    touch(root.path(), &numbered("pkg/m", 16, ".py"))?;
    assert_eq!(
        directory_rules(root.path())?,
        [(Rule::DirectorySize, "pkg".to_owned())]
    );
    Ok(())
}

#[test]
fn subdirectories_with_source_files_count() -> TestResult {
    let root = tempfile::tempdir()?;
    touch(root.path(), &numbered("m", 14, ".py"))?;
    touch(root.path(), &numbered("sub", 2, "/a.py"))?;
    assert_eq!(
        directory_rules(root.path())?,
        [(Rule::DirectorySize, String::new())]
    );
    Ok(())
}

#[test]
fn other_files_do_not_count() -> TestResult {
    let root = tempfile::tempdir()?;
    touch(root.path(), &numbered("m", 15, ".py"))?;
    touch(root.path(), &numbered("snapshot", 10, ".snap"))?;
    touch(root.path(), &numbered("data", 10, "/a.json"))?;
    assert_eq!(directory_rules(root.path())?, []);
    Ok(())
}

#[test]
fn gitignored_files_are_skipped() -> TestResult {
    let root = tempfile::tempdir()?;
    touch(root.path(), &numbered("m", 15, ".py"))?;
    touch(root.path(), &numbered("build/m", 20, ".py"))?;
    fs::write(root.path().join(".gitignore"), "/build\n")?;
    assert_eq!(directory_rules(root.path())?, []);
    Ok(())
}
