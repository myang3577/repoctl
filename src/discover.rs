use std::path::PathBuf;

use ignore::WalkBuilder;

use crate::error::Error;
use crate::lang::Language;

/// Returns the supported source files under `roots`, sorted by path.
pub(crate) fn source_files(roots: &[PathBuf]) -> Result<Vec<(PathBuf, Language)>, Error> {
    let Some((first, rest)) = roots.split_first() else {
        return Ok(Vec::new());
    };
    let mut builder = WalkBuilder::new(first);
    for root in rest {
        builder.add(root);
    }
    // Apply .gitignore files outside a Git repository too, so results do not
    // depend on where the tree is checked out.
    builder.require_git(false);
    let mut files = Vec::new();
    for entry in builder.build() {
        let entry = entry.map_err(Error::Walk)?;
        if !entry.file_type().is_some_and(|kind| kind.is_file()) {
            continue;
        }
        if let Some(language) = Language::from_path(entry.path()) {
            files.push((entry.into_path(), language));
        }
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files.dedup_by(|a, b| a.0 == b.0);
    Ok(files)
}
