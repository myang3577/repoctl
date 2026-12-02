use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{Fatal, Result};
use crate::select::Selection;
use crate::tools::{Config, Scope, Tool};

#[cfg(test)]
mod tests;

const MARK: &str = "repoctl generates this file.";

/// A generated config file that no selected tool uses.
pub(crate) struct Stale {
    pub(crate) path: PathBuf,
    pub(crate) tool: &'static str,
}

/// Returns each file in `files` that is at the generated path of a tool in `tools`, that no
/// selection generates, and that repoctl wrote: it has the header of a generated file, or
/// it is equal to the embedded config. A file that the project wrote stays.
pub(crate) fn find(
    root: &Path,
    tools: &[Tool],
    selections: &[Selection<'_>],
    files: &[PathBuf],
) -> Vec<Stale> {
    let generated: HashSet<PathBuf> = selections
        .iter()
        .flat_map(Selection::config_files)
        .collect();
    let mut seen = HashSet::new();
    let mut stale = Vec::new();
    for tool in tools {
        let Some(config) = &tool.config else { continue };
        for file in files {
            if is_at(tool, config, file)
                && !generated.contains(file)
                && seen.insert(file.clone())
                && written_by_repoctl(root, config, file)
            {
                stale.push(Stale {
                    path: file.clone(),
                    tool: tool.name,
                });
            }
        }
    }
    stale
}

/// Whether `file` is at the generated path of `tool`, in any directory for a `Directory`
/// tool.
fn is_at(tool: &Tool, config: &Config, file: &Path) -> bool {
    let path = Path::new(config.path);
    if matches!(tool.scope, Scope::Directory { .. }) {
        file.ends_with(path)
    } else {
        file == path
    }
}

/// A JSON file without comments has no header, so it is known by its embedded content.
fn written_by_repoctl(root: &Path, config: &Config, file: &Path) -> bool {
    let Ok(text) = fs::read_to_string(root.join(file)) else {
        return false;
    };
    let text = super::lf(&text);
    has_mark(&text) || text == super::lf(config.content)
}

/// One problem for each stale file.
pub(crate) fn problems(stale: &[Stale]) -> Vec<String> {
    stale
        .iter()
        .map(|Stale { path, tool }| {
            format!(
                "{} is a generated file of {tool}, but repoctl does not select {tool} for it. \
                 Run `repoctl fix` to remove it.",
                path.display()
            )
        })
        .collect()
}

/// Removes each stale file.
pub(crate) fn remove(root: &Path, stale: &[Stale]) -> Result<()> {
    for Stale { path, .. } in stale {
        fs::remove_file(root.join(path))
            .map_err(|error| Fatal::one(format!("cannot remove {}: {error}", path.display())))?;
    }
    Ok(())
}

fn has_mark(text: &str) -> bool {
    let first = text.lines().next().unwrap_or_default();
    [first.strip_prefix("# "), first.strip_prefix("// ")]
        .into_iter()
        .flatten()
        .any(|rest| rest.starts_with(MARK))
}
