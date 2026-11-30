//! The check of the lint tables in `Cargo.toml` (design `## Settings`, item 6).

mod levels;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value as Json;
use toml::{Table, Value};

use crate::error::{Fatal, Result};
use crate::run;
use crate::select::Selection;

/// The lint levels of repoctl.
const REQUIRED: &str = include_str!("cargo-lints.toml");

/// Checks each Cargo project of the selection. A workspace root needs each lint of
/// repoctl in `[workspace.lints]`, and each member needs `[lints] workspace = true`. A
/// package that is not in a workspace needs the lints in its own `[lints]` table. Returns
/// one problem for each missing, weaker, or different lint.
pub(crate) fn check(root: &Path, selection: &Selection<'_>) -> Result<Vec<String>> {
    check_with(root, selection, cargo_metadata)
}

/// `metadata` returns the output of `cargo metadata` for a directory.
fn check_with(
    root: &Path,
    selection: &Selection<'_>,
    metadata: impl Fn(&Path) -> Result<Vec<u8>> + Sync,
) -> Result<Vec<String>> {
    let required: Table = REQUIRED
        .parse()
        .map_err(|error| Fatal::one(format!("the embedded lint levels are invalid: {error}")))?;
    let per_dir = run::map(&selection.directories, run::threads(), |directory| {
        check_directory(root, directory, &required, &metadata)
    });
    let mut problems = Vec::new();
    for result in per_dir {
        problems.extend(result?);
    }
    Ok(problems)
}

fn check_directory(
    root: &Path,
    directory: &Path,
    required: &Table,
    metadata: &impl Fn(&Path) -> Result<Vec<u8>>,
) -> Result<Vec<String>> {
    let manifest = directory.join("Cargo.toml");
    let shown = manifest.display().to_string();
    let table = read(&root.join(&manifest))?;
    let mut problems = Vec::new();
    if let Some(workspace) = table.get("workspace").and_then(Value::as_table) {
        let actual = workspace.get("lints").and_then(Value::as_table);
        problems.extend(levels::compare(&shown, "workspace.lints", required, actual));
        check_members(root, directory, &manifest, &table, metadata, &mut problems)?;
    } else {
        let actual = table.get("lints").and_then(Value::as_table);
        problems.extend(levels::compare(&shown, "lints", required, actual));
    }
    Ok(problems)
}

fn check_members(
    root: &Path,
    directory: &Path,
    manifest: &Path,
    root_table: &Table,
    metadata: &impl Fn(&Path) -> Result<Vec<u8>>,
    problems: &mut Vec<String>,
) -> Result<()> {
    let canonical_root = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let root_manifest =
        fs::canonicalize(root.join(manifest)).unwrap_or_else(|_| root.join(manifest));
    for member in members(&root.join(directory), metadata)? {
        let is_root = fs::canonicalize(&member).ok().as_deref() == Some(root_manifest.as_path());
        let member_table = if is_root { None } else { Some(read(&member)?) };
        if !uses_workspace_lints(member_table.as_ref().unwrap_or(root_table)) {
            let name = member
                .strip_prefix(root)
                .or_else(|_| member.strip_prefix(&canonical_root))
                .unwrap_or(&member);
            problems.push(format!(
                "{}: the workspace member needs `[lints]` with `workspace = true`.",
                name.display()
            ));
        }
    }
    Ok(())
}

fn read(path: &Path) -> Result<Table> {
    let text = fs::read_to_string(path)
        .map_err(|error| Fatal::one(format!("cannot read {}: {error}", path.display())))?;
    text.parse()
        .map_err(|error| Fatal::one(format!("{} is not valid TOML: {error}", path.display())))
}

fn uses_workspace_lints(manifest: &Table) -> bool {
    manifest
        .get("lints")
        .and_then(Value::as_table)
        .and_then(|lints| lints.get("workspace"))
        .and_then(Value::as_bool)
        == Some(true)
}

/// The manifest paths of the workspace members. Cargo applies `members` and `exclude`, so
/// repoctl asks Cargo.
fn members(directory: &Path, metadata: &impl Fn(&Path) -> Result<Vec<u8>>) -> Result<Vec<PathBuf>> {
    parse_members(&metadata(directory)?)
        .ok_or_else(|| Fatal::one("cannot read the output of `cargo metadata`"))
}

fn cargo_metadata(directory: &Path) -> Result<Vec<u8>> {
    let output = Command::new("mise")
        .args([
            "x",
            "--",
            "cargo",
            "metadata",
            "--no-deps",
            "--format-version",
            "1",
        ])
        .current_dir(directory)
        .output()
        .map_err(|error| Fatal::one(format!("cannot run mise: {error}")))?;
    if output.status.success() {
        return Ok(output.stdout);
    }
    Err(Fatal::one(format!(
        "`cargo metadata` failed in {}:\n{}",
        directory.display(),
        String::from_utf8_lossy(&output.stderr).trim_end()
    )))
}

fn parse_members(json: &[u8]) -> Option<Vec<PathBuf>> {
    let metadata: Json = serde_json::from_slice(json).ok()?;
    let ids = metadata["workspace_members"].as_array()?;
    let packages = metadata["packages"].as_array()?;
    let by_id: HashMap<&str, &str> = packages
        .iter()
        .filter_map(|package| Some((package["id"].as_str()?, package["manifest_path"].as_str()?)))
        .collect();
    ids.iter()
        .map(|id| by_id.get(id.as_str()?).map(PathBuf::from))
        .collect()
}
