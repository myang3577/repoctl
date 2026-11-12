use std::fs;
use std::path::{Path, PathBuf};

use super::{check_with, levels};
use crate::error::Fatal;
use crate::select::Selection;
use crate::tools::TOOLS;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn required() -> Result<toml::Table, Box<dyn std::error::Error>> {
    Ok(super::REQUIRED.parse()?)
}

fn compare(text: &str) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let manifest: toml::Table = text.parse()?;
    let lints = manifest.get("lints").and_then(toml::Value::as_table);
    Ok(levels::compare("Cargo.toml", "lints", &required()?, lints))
}

/// A `[lints]` table with each lint of repoctl.
fn complete() -> Result<String, Box<dyn std::error::Error>> {
    Ok(required()?
        .iter()
        .map(|(group, lints)| format!("[lints.{group}]\n{}", table_body(lints)))
        .collect::<Vec<_>>()
        .join("\n"))
}

fn table_body(lints: &toml::Value) -> String {
    let mut text = String::new();
    for (name, value) in lints.as_table().into_iter().flatten() {
        text.extend([name.as_str(), " = ", &value.to_string(), "\n"]);
    }
    text
}

#[test]
fn the_embedded_levels_are_valid() -> TestResult {
    assert!(required()?.contains_key("clippy"));
    assert_eq!(compare(&complete()?)?, Vec::<String>::new());
    Ok(())
}

#[test]
fn a_missing_lint_is_a_problem_with_the_fix() -> TestResult {
    let text = complete()?.replace("unwrap_used = \"deny\"\n", "");
    let problems = compare(&text)?;
    assert_eq!(problems.len(), 1);
    assert!(
        problems[0].contains("`unwrap_used` is missing"),
        "{problems:?}"
    );
    assert!(
        problems[0].contains("Add `unwrap_used = \"deny\"`."),
        "{problems:?}"
    );
    Ok(())
}

#[test]
fn a_missing_table_is_a_problem_for_each_lint() -> TestResult {
    let problems = compare("[package]\nname = \"a\"\n")?;
    assert_eq!(
        problems.len(),
        required()?
            .values()
            .map(|t| t.as_table().map_or(0, toml::map::Map::len))
            .sum::<usize>()
    );
    Ok(())
}

#[test]
fn a_weaker_level_is_a_problem() -> TestResult {
    let text = complete()?.replace("unwrap_used = \"deny\"", "unwrap_used = \"warn\"");
    let problems = compare(&text)?;
    assert_eq!(problems.len(), 1);
    assert!(
        problems[0].contains("is \"warn\". It must be \"deny\" or higher."),
        "{problems:?}"
    );
    Ok(())
}

#[test]
fn the_same_and_a_stronger_level_pass() -> TestResult {
    let stronger = complete()?
        .replace("unwrap_used = \"deny\"", "unwrap_used = \"forbid\"")
        .replace(
            "missing_docs = \"deny\"",
            "missing_docs = { level = \"forbid\" }",
        );
    assert_eq!(compare(&stronger)?, Vec::<String>::new());
    Ok(())
}

#[test]
fn a_group_needs_the_same_priority() -> TestResult {
    let text = complete()?.replace(
        "pedantic = { level = \"deny\", priority = -1 }",
        "pedantic = { level = \"deny\", priority = 0 }",
    );
    let problems = compare(&text)?;
    assert_eq!(problems.len(), 1);
    assert!(
        problems[0].contains("has the priority 0. It must be -1."),
        "{problems:?}"
    );
    let without = complete()?.replace(
        "pedantic = { level = \"deny\", priority = -1 }",
        "pedantic = \"deny\"",
    );
    assert_eq!(compare(&without)?.len(), 1);
    Ok(())
}

#[test]
fn an_unknown_level_and_a_value_that_is_not_readable_are_problems() -> TestResult {
    let unknown = complete()?.replace("unwrap_used = \"deny\"", "unwrap_used = \"strict\"");
    assert!(compare(&unknown)?[0].contains("unknown level \"strict\""));
    let number = complete()?.replace("unwrap_used = \"deny\"", "unwrap_used = 1");
    assert!(compare(&number)?[0].contains("cannot read"));
    Ok(())
}

const WORKSPACE_ROOT: &str = "[workspace]\nmembers = [\"crates/*\"]\n";
const MEMBER: &str = "[package]\nname = \"a\"\nversion = \"0.1.0\"\n\n[lints]\nworkspace = true\n";

fn selection_in<'a>(directories: &[&str]) -> Selection<'a> {
    Selection {
        tool: &TOOLS[2],
        files: Vec::new(),
        matched: Vec::new(),
        directories: directories.iter().map(PathBuf::from).collect(),
    }
}

fn write(root: &Path, path: &str, text: &str) -> TestResult {
    let full = root.join(path);
    if let Some(parent) = full.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(full, text)?;
    Ok(())
}

/// The output of `cargo metadata` for the members at `manifests`, relative to `root`.
fn metadata(root: &Path, manifests: &[&str]) -> Vec<u8> {
    let packages: Vec<serde_json::Value> = manifests
        .iter()
        .map(|path| {
            serde_json::json!({
                "id": format!("path+file://{path}"),
                "manifest_path": root.join(path).display().to_string(),
            })
        })
        .collect();
    let ids: Vec<String> = manifests
        .iter()
        .map(|path| format!("path+file://{path}"))
        .collect();
    serde_json::json!({ "packages": packages, "workspace_members": ids })
        .to_string()
        .into_bytes()
}

fn workspace_problems(root: &Path) -> Result<Vec<String>, Fatal> {
    let selection = selection_in(&[""]);
    check_with(root, &selection, |_| {
        Ok(metadata(root, &["crates/a/Cargo.toml", "Cargo.toml"]))
    })
}

#[test]
fn a_workspace_with_the_lints_and_members_that_use_them_passes() -> TestResult {
    let dir = tempfile::tempdir()?;
    let manifest = format!(
        "{WORKSPACE_ROOT}\n{}",
        complete()?.replace("[lints.", "[workspace.lints.")
    );
    write(
        dir.path(),
        "Cargo.toml",
        &format!(
            "{manifest}\n[package]\nname = \"r\"\nversion = \"0.1.0\"\n\n[lints]\nworkspace = true\n"
        ),
    )?;
    write(dir.path(), "crates/a/Cargo.toml", MEMBER)?;
    assert_eq!(workspace_problems(dir.path())?, Vec::<String>::new());
    Ok(())
}

#[test]
fn a_member_without_workspace_lints_and_a_missing_workspace_lint_are_problems() -> TestResult {
    let dir = tempfile::tempdir()?;
    let lints = complete()?
        .replace("[lints.", "[workspace.lints.")
        .replace("todo = \"deny\"\n", "");
    write(
        dir.path(),
        "Cargo.toml",
        &format!(
            "{WORKSPACE_ROOT}\n{lints}\n[package]\nname = \"r\"\nversion = \"0.1.0\"\n\n[lints]\nworkspace = true\n"
        ),
    )?;
    write(
        dir.path(),
        "crates/a/Cargo.toml",
        "[package]\nname = \"a\"\nversion = \"0.1.0\"\n",
    )?;
    let problems = workspace_problems(dir.path())?;
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(problems[0].contains("[workspace.lints.clippy] `todo` is missing"));
    assert!(problems[1].starts_with("crates"));
    assert!(problems[1].contains("needs `[lints]` with `workspace = true`"));
    Ok(())
}

#[test]
fn a_standalone_package_needs_the_lints_in_its_own_table() -> TestResult {
    let dir = tempfile::tempdir()?;
    write(
        dir.path(),
        "tool/Cargo.toml",
        &format!(
            "[package]\nname = \"t\"\nversion = \"0.1.0\"\n\n{}",
            complete()?
        ),
    )?;
    write(
        dir.path(),
        "other/Cargo.toml",
        "[package]\nname = \"o\"\nversion = \"0.1.0\"\n",
    )?;
    let selection = selection_in(&["tool", "other"]);
    let problems = check_with(dir.path(), &selection, |_| Err(Fatal::one("no metadata")))
        .map_err(|e| e.to_string())?;
    assert!(
        problems.iter().all(|problem| problem.starts_with("other")),
        "{problems:?}"
    );
    assert!(problems[0].contains("[lints.clippy] `all` is missing"));
    Ok(())
}

#[test]
fn a_failed_cargo_metadata_is_an_error() -> TestResult {
    let dir = tempfile::tempdir()?;
    write(dir.path(), "Cargo.toml", WORKSPACE_ROOT)?;
    let selection = selection_in(&[""]);
    let error = check_with(dir.path(), &selection, |_| Err(Fatal::one("boom"))).err();
    assert!(error.is_some_and(|fatal| fatal.to_string() == "boom"));
    let invalid = check_with(dir.path(), &selection, |_| Ok(b"{}".to_vec())).err();
    assert!(invalid.is_some_and(|fatal| fatal.to_string().contains("cannot read the output")));
    Ok(())
}
