//! Selection: which tools run, and which files each tool gets.

mod markers;

#[cfg(test)]
mod markers_tests;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use globset::{Glob, GlobSet, GlobSetBuilder};

use crate::error::{Fatal, Result};
use crate::exceptions::Exceptions;
use crate::tools::{Scope, Tool};

/// A tool with the files that selected it.
pub(crate) struct Selection<'a> {
    pub(crate) tool: &'a Tool,
    /// The files of the tool, in the order of the file list. For a `Directory` tool these
    /// are the files that selected it.
    pub(crate) files: Vec<PathBuf>,
    /// The globs of the tool that matched at least one file, in the order of the tool.
    pub(crate) matched: Vec<&'static str>,
    /// The directories of a `Directory` tool, relative to the root. The root is the
    /// empty path. Empty for other tools.
    pub(crate) directories: Vec<PathBuf>,
}

impl Selection<'_> {
    /// The paths of the generated config file of the tool, relative to the root: one
    /// in the root, or one in each directory of a `Directory` tool.
    pub(crate) fn config_files(&self) -> Vec<PathBuf> {
        let Some(config) = &self.tool.config else {
            return Vec::new();
        };
        match self.tool.scope {
            Scope::Directory { .. } => self
                .directories
                .iter()
                .map(|directory| directory.join(config.path))
                .collect(),
            _ => vec![PathBuf::from(config.path)],
        }
    }
}

/// Selects each tool that has at least one file in `listed` that matches its globs. The
/// result is in the order of `tools`. `listed` is the full file list, or the staged
/// files. `all` is the full file list: a `Whole` tool gets all its matching files, and the
/// marker directories of a `Directory` tool come from it, because a staged list rarely
/// has the marker. A `Directory` tool runs in a marker directory when a listed file inside
/// it matches the globs of the tool, and the deepest marker directory owns the file.
/// The generated config files of all tools are not matched, so a tool is never selected
/// for its own config file. A file that a `skip` entry names for a tool is not a file of
/// that tool.
pub(crate) fn select<'a>(
    tools: &'a [Tool],
    listed: &[PathBuf],
    all: &[PathBuf],
    root: &Path,
    exceptions: &Exceptions,
) -> Result<Vec<Selection<'a>>> {
    let generated: Vec<&Path> = tools
        .iter()
        .filter_map(|tool| tool.config.as_ref())
        .map(|config| Path::new(config.path))
        .collect();
    let mut selections = Vec::new();
    for tool in tools {
        let globs = compile(tool)?;
        let matching = |files: &[PathBuf]| {
            let mut selected = Vec::new();
            let mut matched = BTreeSet::new();
            for file in files {
                let hits = globs.matches(file);
                if !hits.is_empty()
                    && !generated.contains(&file.as_path())
                    && !exceptions.skipped(tool.name, file)
                {
                    matched.extend(hits);
                    selected.push(file.clone());
                }
            }
            (selected, matched)
        };
        let (mut selected, mut matched) = matching(listed);
        if selected.is_empty() {
            continue;
        }
        let mut directories = Vec::new();
        match &tool.scope {
            Scope::Files | Scope::EachFile => {}
            Scope::Whole => (selected, matched) = matching(all),
            Scope::Directory { markers } => {
                let found = markers::directories(markers, all, root)?;
                directories = owners(&found, &selected);
                selected.retain(|file| directories.contains(&owner(&found, file)));
            }
        }
        if !selected.is_empty() {
            selections.push(Selection {
                tool,
                files: selected,
                matched: matched.into_iter().map(|index| tool.globs[index]).collect(),
                directories,
            });
        }
    }
    Ok(selections)
}

/// The deepest marker directory that contains `file`. Files outside all marker
/// directories have the root as their owner, which is not a marker directory then.
fn owner(found: &[PathBuf], file: &Path) -> PathBuf {
    found
        .iter()
        .filter(|directory| file.starts_with(directory))
        .max_by_key(|directory| directory.components().count())
        .cloned()
        .unwrap_or_default()
}

/// The marker directories that own at least one of `files`, in the order of `found`.
fn owners(found: &[PathBuf], files: &[PathBuf]) -> Vec<PathBuf> {
    let used: BTreeSet<PathBuf> = files
        .iter()
        .filter(|file| found.iter().any(|directory| file.starts_with(directory)))
        .map(|file| owner(found, file))
        .collect();
    found
        .iter()
        .filter(|directory| used.contains(*directory))
        .cloned()
        .collect()
}

fn compile(tool: &Tool) -> Result<GlobSet> {
    let invalid = |error: globset::Error| {
        Fatal::one(format!(
            "invalid glob in the table entry of {}: {error}",
            tool.name
        ))
    };
    let mut builder = GlobSetBuilder::new();
    for glob in tool.globs {
        builder.add(Glob::new(glob).map_err(invalid)?);
    }
    builder.build().map_err(invalid)
}
