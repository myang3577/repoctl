use std::path::{Path, PathBuf};

use ignore::WalkBuilder;

use crate::attributes::Attributes;
use crate::error::Error;
use crate::lang::Language;

/// Returns the supported source files under `roots`, sorted by path. Files that
/// `.gitattributes` marks as generated or vendored are not included.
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
    let mut directories = Vec::new();
    for root in roots {
        directories.extend(repository_directories(root)?);
    }
    let mut candidates = Vec::new();
    for entry in builder.build() {
        let entry = entry.map_err(Error::Walk)?;
        if entry.file_type().is_some_and(|kind| kind.is_dir()) {
            directories.push(absolute(entry.path())?);
        } else if let Some(language) = Language::from_path(entry.path()) {
            candidates.push((entry.into_path(), language));
        }
    }
    directories.sort();
    directories.dedup();
    let attributes = Attributes::read(&directories)?;
    let mut files = Vec::new();
    for (path, language) in candidates {
        if !attributes.skips(&absolute(&path)?) {
            files.push((path, language));
        }
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files.dedup_by(|a, b| a.0 == b.0);
    Ok(files)
}

/// Returns `root` and its ancestors up to the root of the Git repository. The
/// `.gitattributes` files there apply to `root`. Outside a repository there are none.
fn repository_directories(root: &Path) -> Result<Vec<PathBuf>, Error> {
    let root = absolute(root)?;
    let start = if root.is_dir() {
        root.as_path()
    } else {
        root.parent().unwrap_or(root.as_path())
    };
    let mut found = Vec::new();
    for directory in start.ancestors() {
        found.push(directory.to_path_buf());
        if directory.join(".git").exists() {
            return Ok(found);
        }
    }
    Ok(Vec::new())
}

fn absolute(path: &Path) -> Result<PathBuf, Error> {
    std::path::absolute(path).map_err(|source| Error::Read {
        path: path.to_path_buf(),
        source,
    })
}
