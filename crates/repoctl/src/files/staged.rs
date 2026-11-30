use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::{generated_or_vendored, git, nul_separated};
use crate::error::{Fatal, Result};

/// Returns the files of the next commit, relative to `root` and sorted: the added,
/// copied, modified, and renamed files, without the files that `.gitattributes` marks as
/// generated or vendored, and without symlinks or submodules. A staged file that also has
/// unstaged changes is an error, because the tools read the working tree and would not
/// check the content of the commit.
pub(crate) fn staged(root: &Path) -> Result<Vec<PathBuf>> {
    let listed = git::run(
        root,
        &[
            "-c",
            "diff.relative=false",
            "diff",
            "--cached",
            "--raw",
            "--no-renames",
            "-z",
            "--diff-filter=AM",
        ],
        &[],
    )?;
    let fields = nul_separated(&listed)?;
    let mut files: Vec<PathBuf> = fields
        .as_chunks::<2>()
        .0
        .iter()
        .filter(|pair| is_regular_entry(pair[0]))
        .map(|pair| PathBuf::from(pair[1]))
        .collect();
    files.sort();
    files.dedup();
    let skipped = generated_or_vendored(root, &files)?;
    files.retain(|file| !skipped.contains(file));
    if files.is_empty() {
        return Ok(files);
    }
    let changed = git::run(
        root,
        &["-c", "diff.relative=false", "diff", "--name-only", "-z"],
        &[],
    )?;
    let unstaged: HashSet<&str> = nul_separated(&changed)?.into_iter().collect();
    let both: Vec<String> = files
        .iter()
        .map(|file| file.to_string_lossy().into_owned())
        .filter(|name| unstaged.contains(name.as_str()))
        .collect();
    if both.is_empty() {
        return Ok(files);
    }
    let mut problems = vec![
        "these staged files also have unstaged changes. The tools check the working tree, so \
         they would not check the commit."
            .to_owned(),
    ];
    problems.extend(both.into_iter().map(|name| format!("  {name}")));
    problems.push(
        "Stage the changes (`git add`) or revert them, then run the command again.".to_owned(),
    );
    Err(Fatal(problems))
}

/// True when the `git diff --raw` metadata line describes a regular file (`100644` or
/// `100755`), excluding symlinks (`120000`) and gitlinks (`160000`).
fn is_regular_entry(meta: &str) -> bool {
    meta.split_whitespace()
        .nth(1)
        .is_some_and(|mode| matches!(mode, "100644" | "100755"))
}
