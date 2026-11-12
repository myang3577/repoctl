use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{Fatal, Result};
use crate::tools::Markers;

/// Returns the marker directories in the file list, relative to `root`. The root
/// directory is the empty path.
pub(super) fn directories(
    markers: &Markers,
    files: &[PathBuf],
    root: &Path,
) -> Result<Vec<PathBuf>> {
    match markers {
        Markers::CargoRoot => cargo_roots(files, root),
        Markers::PackageRoot => Ok(package_roots(files)),
        Markers::FileName(name) => Ok(with_file_name(files, name)),
    }
}

fn parent(file: &Path) -> PathBuf {
    file.parent().map(Path::to_path_buf).unwrap_or_default()
}

/// A `Cargo.toml` is a marker when it has a `[workspace]` table, or when no `Cargo.toml`
/// in a parent directory has one.
fn cargo_roots(files: &[PathBuf], root: &Path) -> Result<Vec<PathBuf>> {
    let mut manifests = BTreeSet::new();
    let mut workspaces = BTreeSet::new();
    for file in files
        .iter()
        .filter(|file| file.file_name().is_some_and(|name| name == "Cargo.toml"))
    {
        let text = fs::read_to_string(root.join(file))
            .map_err(|error| Fatal::one(format!("cannot read {}: {error}", file.display())))?;
        let table: toml::Table = text.parse().map_err(|error| {
            Fatal::one(format!("{} is not valid TOML: {error}", file.display()))
        })?;
        let directory = parent(file);
        if table.get("workspace").is_some_and(toml::Value::is_table) {
            workspaces.insert(directory.clone());
        }
        manifests.insert(directory);
    }
    Ok(manifests
        .into_iter()
        .filter(|directory| {
            workspaces.contains(directory)
                || !workspaces
                    .iter()
                    .any(|workspace| directory != workspace && directory.starts_with(workspace))
        })
        .collect())
}

/// Each directory that has a file with the given name, in the order of the file list
/// without duplicates.
fn with_file_name(files: &[PathBuf], name: &str) -> Vec<PathBuf> {
    let found: BTreeSet<PathBuf> = files
        .iter()
        .filter(|file| file.file_name().is_some_and(|found| found == name))
        .map(|file| parent(file))
        .collect();
    found.into_iter().collect()
}

/// A `package.json` is a root when no `package.json` in a parent directory is in the list.
fn package_roots(files: &[PathBuf]) -> Vec<PathBuf> {
    let all = with_file_name(files, "package.json");
    all.iter()
        .filter(|directory| {
            !all.iter()
                .any(|other| *directory != other && directory.starts_with(other))
        })
        .cloned()
        .collect()
}
