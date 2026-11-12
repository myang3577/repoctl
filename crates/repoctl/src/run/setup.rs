use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::mise::directories;
use crate::select::Selection;

/// Returns one problem for each setup path that is missing in a working directory, with
/// the tools that need it. The project owns the setup step, so repoctl does not run it.
pub(super) fn problems(selections: &[Selection<'_>], root: &Path) -> Vec<String> {
    let mut missing: BTreeMap<(PathBuf, &str, &str), Vec<&str>> = BTreeMap::new();
    for selection in selections {
        for directory in directories(selection, root) {
            for setup in selection.tool.setup {
                if !directory.join(setup.path).exists() {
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
