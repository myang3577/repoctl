//! The Python projects of a repository, and the settings that ruff takes from them.
//!
//! ruff reads `requires-python` and the `src` layout from a `pyproject.toml` next to its
//! config file. The generated `ruff.toml` is in the root, so repoctl writes these values.

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use crate::error::{Fatal, Result};

/// The minor versions of Python 3 that the pinned ruff accepts as `target-version`.
const KNOWN_MINORS: std::ops::RangeInclusive<u64> = 7..=15;

/// The operators of `requires-python` that give a lowest version. ruff ignores the others.
/// A longer operator comes before its prefix.
const LOWER_BOUNDS: &[&str] = &["===", "==", "~=", ">=", ">"];

/// One directory with a `pyproject.toml`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Project {
    /// Relative to the root, with `/` between the parts. Empty for the root.
    pub(crate) directory: String,
    /// The minor version of the lowest Python 3 of `requires-python`, as ruff finds it.
    pub(crate) minor: Option<u64>,
}

/// The values of the generated ruff config that come from the projects.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Settings {
    /// The directories of first-party code: each project directory and its `src`.
    pub(crate) src: Vec<String>,
    /// The Python version of all files that `per_file` does not name, such as `py312`.
    pub(crate) target: Option<String>,
    /// A glob of a project directory and its Python version, when the versions differ.
    pub(crate) per_file: Vec<(String, String)>,
}

impl Settings {
    pub(crate) fn is_empty(&self) -> bool {
        self.src.is_empty() && self.target.is_none() && self.per_file.is_empty()
    }
}

/// The project of each `pyproject.toml` in `files`, in the order of the directories. A file
/// that cannot be read or parsed has no version: the tools report such a file.
pub(crate) fn projects(root: &Path, files: &[PathBuf]) -> Vec<Project> {
    let mut found: Vec<Project> = files
        .iter()
        .filter(|file| {
            file.file_name()
                .is_some_and(|name| name == "pyproject.toml")
        })
        .map(|file| Project {
            directory: file.parent().map(portable).unwrap_or_default(),
            minor: std::fs::read_to_string(root.join(file))
                .ok()
                .and_then(|text| requires_python(&text))
                .and_then(|specifiers| lowest_minor(&specifiers)),
        })
        .collect();
    found.sort_by(|a, b| a.directory.cmp(&b.directory));
    found
}

fn portable(path: &Path) -> String {
    path.iter()
        .map(|part| part.to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

fn requires_python(text: &str) -> Option<String> {
    let manifest: toml::Table = text.parse().ok()?;
    let value = manifest.get("project")?.get("requires-python")?;
    value.as_str().map(str::to_owned)
}

/// The lowest `major.minor` of the specifiers that give a lower bound, when it is a Python 3
/// version that ruff knows. This is the rule of ruff: `>=3.9,<4` and `~=3.9.2` give 9, and
/// `<3.13` and `>=3` give no version.
fn lowest_minor(specifiers: &str) -> Option<u64> {
    let lowest = specifiers.split(',').filter_map(lower_bound).min()?;
    match lowest {
        (3, minor) if KNOWN_MINORS.contains(&minor) => Some(minor),
        _ => None,
    }
}

/// The `major.minor` of one specifier, when its operator gives a lower bound.
fn lower_bound(specifier: &str) -> Option<(u64, u64)> {
    let version = LOWER_BOUNDS
        .iter()
        .find_map(|operator| specifier.trim().strip_prefix(operator))?;
    let mut parts = version.trim().split('.').map(leading_number);
    Some((parts.next()??, parts.next()??))
}

/// The number at the start of a version part: `0rc1` gives 0, and `*` gives none.
fn leading_number(part: &str) -> Option<u64> {
    let end = part
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(part.len());
    part[..end].parse().ok()
}

/// The ruff settings of the projects. One version for all projects is the `target-version`.
/// With different versions, the version of the root project is the `target-version`, and each
/// other project gets its version for the files below its directory.
pub(crate) fn settings(projects: &[Project]) -> Result<Settings> {
    let mut src = Vec::new();
    for project in projects {
        if project.directory.is_empty() {
            src.extend([".".to_owned(), "src".to_owned()]);
        } else {
            src.extend([
                project.directory.clone(),
                format!("{}/src", project.directory),
            ]);
        }
    }
    let mut minors: Vec<u64> = projects
        .iter()
        .filter_map(|project| project.minor)
        .collect();
    minors.sort_unstable();
    minors.dedup();
    let base = match minors.as_slice() {
        [one] => Some(*one),
        _ => projects
            .iter()
            .find(|project| project.directory.is_empty())
            .and_then(|project| project.minor),
    };
    Ok(Settings {
        src,
        target: base.map(name),
        per_file: per_file(projects, base)?
            .into_iter()
            .map(|(directory, minor)| (format!("{directory}/**"), name(minor)))
            .collect(),
    })
}

/// The projects below the root whose version is not the version that their files have
/// without an entry. ruff has no order for two globs that match one file, so a project with
/// an entry cannot contain a project with a different version.
fn per_file(projects: &[Project], base: Option<u64>) -> Result<Vec<(&str, u64)>> {
    let mut entries: Vec<(&str, u64)> = Vec::new();
    for project in projects {
        let (Some(minor), false) = (project.minor, project.directory.is_empty()) else {
            continue;
        };
        let outer = entries
            .iter()
            .find(|(directory, _)| inside(&project.directory, directory));
        if outer.map(|(_, minor)| *minor).or(base) == Some(minor) {
            continue;
        }
        if let Some((directory, other)) = outer {
            return Err(Fatal::one(format!(
                "{}/pyproject.toml requires Python 3.{minor}, and {directory}/pyproject.toml \
                 requires Python 3.{other}. ruff cannot use two Python versions for a project \
                 inside a project. Use one `requires-python` for both.",
                project.directory
            )));
        }
        entries.push((&project.directory, minor));
    }
    Ok(entries)
}

fn inside(directory: &str, outer: &str) -> bool {
    directory
        .strip_prefix(outer)
        .is_some_and(|rest| rest.starts_with('/'))
}

fn name(minor: u64) -> String {
    format!("py3{minor}")
}
