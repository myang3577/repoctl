//! Selection: which tools run, and which files each tool gets.

mod layouts;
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
use crate::tools::{AllowSupport, Scope, Tool};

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
    /// The arguments that follow the check command in each directory: the ones of the layout
    /// rules of the tool, then the ones of the `allow` entries of the directory. It has one
    /// entry for each of `directories`, and it is empty for other tools.
    pub(crate) arguments: Vec<Vec<String>>,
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

#[cfg(test)]
impl<'a> Selection<'a> {
    /// A selection of a `Directory` tool in `directories`, with no files and no layout
    /// arguments.
    pub(crate) fn in_directories(tool: &'a Tool, directories: &[&str]) -> Self {
        Self {
            tool,
            files: Vec::new(),
            matched: Vec::new(),
            directories: directories.iter().map(PathBuf::from).collect(),
            arguments: directories.iter().map(|_| Vec::new()).collect(),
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
/// for its own config file. A file that matches the excludes of a tool, or that a `skip`
/// entry names for a tool, is not a file of that tool.
pub(crate) fn select<'a>(
    tools: &'a [Tool],
    listed: &[PathBuf],
    all: &[PathBuf],
    root: &Path,
    exceptions: &Exceptions,
) -> Result<Vec<Selection<'a>>> {
    let mut selections = Vec::new();
    for tool in tools {
        let globs = compile(tool, tool.globs)?;
        let excludes = compile(tool, tool.excludes)?;
        let matching = |files: &[PathBuf]| {
            let mut selected = Vec::new();
            let mut matched = BTreeSet::new();
            for file in files {
                let hits = globs.matches(file);
                if !hits.is_empty()
                    && !excludes.is_match(file)
                    && !generated(tools, file)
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
        let (mut directories, mut arguments) = (Vec::new(), Vec::new());
        match &tool.scope {
            Scope::Files | Scope::Repository => {}
            Scope::Whole => (selected, matched) = matching(all),
            Scope::Directory { markers } => {
                let found = markers::directories(markers, all, root)?;
                let owned = Owned {
                    found: &found,
                    selected: &selected,
                    all,
                };
                (directories, arguments) = with_arguments(tool, &owned, root, exceptions)?;
                selected.retain(|file| directories.contains(&owner(&found, file)));
            }
        }
        if !selected.is_empty() {
            selections.push(Selection {
                tool,
                files: selected,
                matched: matched.into_iter().map(|index| tool.globs[index]).collect(),
                directories,
                arguments,
            });
        }
    }
    Ok(selections)
}

/// Whether `file` is the generated config file of one of `tools`. The generated file of a
/// `Directory` tool is in each of its directories, so a file with its name is generated in any
/// directory.
fn generated(tools: &[Tool], file: &Path) -> bool {
    tools.iter().any(|tool| {
        tool.config.as_ref().is_some_and(|config| match tool.scope {
            Scope::Directory { .. } => file.file_name() == Path::new(config.path).file_name(),
            _ => file == Path::new(config.path),
        })
    })
}

/// The file lists that give the directories of a `Directory` tool.
struct Owned<'a> {
    /// The marker directories of the tool.
    found: &'a [PathBuf],
    /// The listed files of the tool.
    selected: &'a [PathBuf],
    /// The full file list.
    all: &'a [PathBuf],
}

/// The marker directories that own a selected file and that a layout rule of the tool accepts,
/// each with its arguments: the ones of the layout rule, then the ones of the `allow` entries
/// of the directory. A layout is a property of the module, so it uses all files.
fn with_arguments(
    tool: &Tool,
    owned: &Owned<'_>,
    root: &Path,
    exceptions: &Exceptions,
) -> Result<(Vec<PathBuf>, Vec<Vec<String>>)> {
    let mut directories = Vec::new();
    let mut arguments = Vec::new();
    for directory in owners(owned.found, owned.selected) {
        let files: Vec<&Path> = owned
            .all
            .iter()
            .filter(|file| owner(owned.found, file) == directory)
            .map(PathBuf::as_path)
            .collect();
        let Some(layout) = layouts::choose(tool.layouts, &directory, &files, root)? else {
            continue;
        };
        let mut chosen: Vec<String> = layout.iter().map(|&argument| argument.to_owned()).collect();
        if tool.allow == Some(AllowSupport::Deptry) {
            chosen.extend(exceptions.package_arguments(tool.name, &directory));
        }
        directories.push(directory);
        arguments.push(chosen);
    }
    Ok((directories, arguments))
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

fn compile(tool: &Tool, globs: &[&str]) -> Result<GlobSet> {
    let invalid = |error: globset::Error| {
        Fatal::one(format!(
            "invalid glob in the table entry of {}: {error}",
            tool.name
        ))
    };
    let mut builder = GlobSetBuilder::new();
    for glob in globs {
        builder.add(Glob::new(glob).map_err(invalid)?);
    }
    builder.build().map_err(invalid)
}
