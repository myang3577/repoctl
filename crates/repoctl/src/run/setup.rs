use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::mise::directories;
use crate::select::Selection;

/// Returns one problem for each setup path that is missing in a working directory (and its
/// ancestors up to `root`, for hoisted workspaces), with the tools that need it.
pub(super) fn problems(selections: &[Selection<'_>], root: &Path) -> Vec<String> {
    let mut missing: BTreeMap<(PathBuf, &str, &str), Vec<&str>> = BTreeMap::new();
    for selection in selections {
        for directory in directories(selection, root) {
            for setup in selection.tool.setup {
                if !exists_up_to(&directory, root, setup.path) {
                    missing
                        .entry((directory.clone(), setup.path, setup.hint))
                        .or_default()
                        .push(selection.tool.name);
                }
            }
        }
    }
    missing
        .into_iter()
        .map(|((directory, path, hint), tools)| {
            format!(
                "{path} is missing in {} (needed by {}). {hint}",
                directory.display(),
                tools.join(", ")
            )
        })
        .collect()
}

fn exists_up_to(directory: &Path, root: &Path, relative: &str) -> bool {
    for ancestor in directory.ancestors() {
        if ancestor.join(relative).exists() {
            return true;
        }
        if ancestor == root {
            break;
        }
    }
    false
}
