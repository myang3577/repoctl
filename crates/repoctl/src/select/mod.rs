//! Selection: which tools run, and which files each tool gets.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use globset::{Glob, GlobSet, GlobSetBuilder};

use crate::error::{Fatal, Result};
use crate::exceptions::Exceptions;
use crate::tools::Tool;

/// A tool with the files that selected it.
pub(crate) struct Selection<'a> {
    pub(crate) tool: &'a Tool,
    /// The files that match a glob of the tool, in the order of the file list.
    pub(crate) files: Vec<PathBuf>,
    /// The globs of the tool that matched at least one file, in the order of the tool.
    pub(crate) matched: Vec<&'static str>,
}

/// Selects each tool that has at least one file that matches its globs. The result
/// is in the order of `tools`. The generated config files of all tools are not
/// matched, so a tool is never selected for its own config file. A file that a `skip`
/// entry names for a tool is not a file of that tool.
pub(crate) fn select<'a>(
    tools: &'a [Tool],
    files: &[PathBuf],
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
        if !selected.is_empty() {
            selections.push(Selection {
                tool,
                files: selected,
                matched: matched.into_iter().map(|index| tool.globs[index]).collect(),
            });
        }
    }
    Ok(selections)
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
