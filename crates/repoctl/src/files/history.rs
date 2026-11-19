use std::path::Path;

use super::git;
use crate::error::{Fatal, Result};

/// The commits that a scan of the branch covers.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Commits {
    /// All commits of `HEAD`. The repository has no remote default branch.
    All,
    /// The commits after this merge base, up to `HEAD`.
    Since(String),
    /// None: `HEAD` is the merge base.
    Empty,
}

/// Finds the commits of `HEAD` that are not on the remote default branch, which is the
/// ref that `refs/remotes/origin/HEAD` points to. Without that ref, or without a merge
/// base, it is all commits.
pub(crate) fn commits(root: &Path) -> Result<Commits> {
    let Ok(default) = git::run(root, &["symbolic-ref", "refs/remotes/origin/HEAD"], &[]) else {
        return Ok(Commits::All);
    };
    let default = line(default)?;
    let Ok(base) = git::run(root, &["merge-base", "HEAD", &default], &[]) else {
        return Ok(Commits::All);
    };
    let base = line(base)?;
    if base == line(git::run(root, &["rev-parse", "HEAD"], &[])?)? {
        return Ok(Commits::Empty);
    }
    Ok(Commits::Since(base))
}

fn line(output: Vec<u8>) -> Result<String> {
    let text =
        String::from_utf8(output).map_err(|_| Fatal::one("Git printed text that is not UTF-8"))?;
    Ok(text.trim_end_matches(['\n', '\r']).to_owned())
}

#[cfg(test)]
mod tests;
