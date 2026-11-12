use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::{generated_or_vendored, git, nul_separated};
use crate::error::{Fatal, Result};

/// Returns the files of the next commit, relative to `root` and sorted: the added,
/// copied, modified, and renamed files, without the files that `.gitattributes` marks as
/// generated or vendored. A staged file that also has unstaged changes is an error,
/// because the tools read the working tree and would not check the content of the commit.
pub(crate) fn staged(root: &Path) -> Result<Vec<PathBuf>> {
    let listed = git::run(
        root,
        &[
            "diff",
            "--cached",
            "--name-only",
            "-z",
            "--diff-filter=ACMR",
        ],
        &[],
    )?;
    let mut files: Vec<PathBuf> = nul_separated(&listed)?
        .into_iter()
        .map(PathBuf::from)
        .collect();
    files.sort();
    files.dedup();
    let skipped = generated_or_vendored(root, &files)?;
    files.retain(|file| !skipped.contains(file));
    let changed = git::run(root, &["diff", "--name-only", "-z"], &[])?;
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
