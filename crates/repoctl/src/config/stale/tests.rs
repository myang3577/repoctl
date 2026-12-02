use std::fs;
use std::path::{Path, PathBuf};

use super::{find, problems, remove};
use crate::select::Selection;
use crate::tools::fixtures::{BASE, MANAGED_SOURCE, config};
use crate::tools::{Markers, Scope, Tool};

const TOOL: Tool = Tool {
    config: Some(config("a = 1\n")),
    source: MANAGED_SOURCE,
    ..BASE
};

const DIRECTORY_TOOL: Tool = Tool {
    scope: Scope::Directory {
        markers: Markers::CargoRoot,
    },
    ..TOOL
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The paths of the stale files in `root`, which holds `files` with their text. The
/// directories of the files must exist.
fn stale_paths(
    root: &Path,
    tool: &Tool,
    selections: &[Selection<'_>],
    files: &[(&str, &str)],
) -> Result<Vec<PathBuf>, Box<dyn std::error::Error>> {
    let mut listed = Vec::new();
    for (name, text) in files {
        fs::write(root.join(name), text)?;
        listed.push(PathBuf::from(name));
    }
    Ok(find(root, std::slice::from_ref(tool), selections, &listed)
        .into_iter()
        .map(|stale| stale.path)
        .collect())
}

#[test]
fn a_file_equal_to_the_embedded_config_is_stale() -> TestResult {
    let dir = tempfile::tempdir()?;
    let found = stale_paths(dir.path(), &TOOL, &[], &[("demo.toml", "a = 1\r\n")])?;
    assert_eq!(found, [PathBuf::from("demo.toml")]);
    Ok(())
}

#[test]
fn a_file_with_the_header_is_stale() -> TestResult {
    let dir = tempfile::tempdir()?;
    let toml = "# repoctl generates this file. A manual edit fails `repoctl check`.\nb = 2\n";
    let json = "// repoctl generates this file.\n{}\n";
    let toml_found = stale_paths(dir.path(), &TOOL, &[], &[("demo.toml", toml)])?;
    assert_eq!(toml_found, [PathBuf::from("demo.toml")]);
    let json_found = stale_paths(dir.path(), &TOOL, &[], &[("demo.toml", json)])?;
    assert_eq!(json_found, [PathBuf::from("demo.toml")]);
    Ok(())
}

#[test]
fn a_file_that_the_project_wrote_is_not_stale() -> TestResult {
    let dir = tempfile::tempdir()?;
    let found = stale_paths(
        dir.path(),
        &TOOL,
        &[],
        &[("demo.toml", "a = 2\n# repoctl generates this file.\n")],
    )?;
    assert_eq!(found, Vec::<PathBuf>::new());
    Ok(())
}

#[test]
fn a_file_that_a_selection_generates_is_not_stale() -> TestResult {
    let dir = tempfile::tempdir()?;
    let found = stale_paths(
        dir.path(),
        &TOOL,
        &[Selection::in_directories(&TOOL, &[])],
        &[("demo.toml", "a = 1\n")],
    )?;
    assert_eq!(found, Vec::<PathBuf>::new());
    Ok(())
}

#[test]
fn only_the_root_path_of_a_root_tool_is_stale() -> TestResult {
    let dir = tempfile::tempdir()?;
    fs::create_dir(dir.path().join("sub"))?;
    let found = stale_paths(dir.path(), &TOOL, &[], &[("sub/demo.toml", "a = 1\n")])?;
    assert_eq!(found, Vec::<PathBuf>::new());
    Ok(())
}

#[test]
fn a_directory_tool_has_stale_files_in_directories_it_does_not_select() -> TestResult {
    let dir = tempfile::tempdir()?;
    fs::create_dir(dir.path().join("a"))?;
    fs::create_dir(dir.path().join("b"))?;
    let selections = vec![Selection::in_directories(&DIRECTORY_TOOL, &["a"])];
    let found = stale_paths(
        dir.path(),
        &DIRECTORY_TOOL,
        &selections,
        &[("a/demo.toml", "a = 1\n"), ("b/demo.toml", "a = 1\n")],
    )?;
    assert_eq!(found, [PathBuf::from("b/demo.toml")]);
    Ok(())
}

#[test]
fn a_missing_file_is_not_stale() {
    let dir = Path::new("/nonexistent-repoctl-dir");
    let found = find(dir, &[TOOL], &[], &[PathBuf::from("demo.toml")]);
    assert!(found.is_empty());
}

#[test]
fn remove_deletes_the_stale_files_and_problems_name_the_tool() -> TestResult {
    let dir = tempfile::tempdir()?;
    fs::write(dir.path().join("demo.toml"), "a = 1\n")?;
    let stale = find(dir.path(), &[TOOL], &[], &[PathBuf::from("demo.toml")]);
    let reported = problems(&stale);
    assert_eq!(reported.len(), 1);
    assert!(reported[0].starts_with("demo.toml is a generated file of demo"));
    assert!(reported[0].contains("repoctl fix"));
    remove(dir.path(), &stale).map_err(|e| e.to_string())?;
    assert!(!dir.path().join("demo.toml").exists());
    assert!(remove(dir.path(), &stale).is_err());
    Ok(())
}
