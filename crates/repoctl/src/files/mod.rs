//! File discovery: the repository root and the files that the tools may check.

mod git;
mod history;
mod staged;

#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::error::{Fatal, Result};

pub(crate) use history::{Commits, commits};
pub(crate) use staged::staged;

/// Returns the root of the Git repository of the current directory.
pub(crate) fn root() -> Result<PathBuf> {
    let output = git::run(Path::new("."), &["rev-parse", "--show-toplevel"], &[])?;
    let text = String::from_utf8(output)
        .map_err(|_| Fatal::one("the repository root is not valid UTF-8"))?;
    Ok(PathBuf::from(text.trim_end_matches(['\n', '\r'])))
}

/// Returns the files of the repository, relative to `root` and sorted. These are the
/// tracked files and the untracked files that Git does not ignore, without the files
/// that exist no more. gitleaks also scans the generated and vendored files of this list.
pub(crate) fn listed(root: &Path) -> Result<Vec<PathBuf>> {
    let output = git::run(
        root,
        &[
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ],
        &[],
    )?;
    let mut files = Vec::new();
    for name in nul_separated(&output)? {
        // `ls-files` also lists tracked files that are deleted from the working tree,
        // and submodules/symlinks must not be treated as regular files.
        if is_regular_file(&root.join(name)) {
            files.push(PathBuf::from(name));
        }
    }
    files.sort();
    files.dedup();
    Ok(files)
}

/// Returns the files of `listed` that the tools may check: all of them, without the files
/// that `.gitattributes` marks as generated or vendored.
pub(crate) fn checked(root: &Path, listed: &[PathBuf]) -> Result<Vec<PathBuf>> {
    let skipped = generated_or_vendored(root, listed)?;
    Ok(listed
        .iter()
        .filter(|file| !skipped.contains(*file))
        .cloned()
        .collect())
}

fn is_regular_file(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_file())
}

fn generated_or_vendored(root: &Path, files: &[PathBuf]) -> Result<HashSet<PathBuf>> {
    if files.is_empty() {
        return Ok(HashSet::new());
    }
    let mut input = Vec::new();
    for file in files {
        input.extend_from_slice(file.to_string_lossy().as_bytes());
        input.push(0);
    }
    let output = git::run(
        root,
        &[
            "check-attr",
            "-z",
            "--stdin",
            "linguist-generated",
            "linguist-vendored",
        ],
        &input,
    )?;
    // The output is one `path`, `attribute`, `value` triple for each path and attribute.
    let fields = nul_separated(&output)?;
    Ok(fields
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|triple| matches!(triple[2], "set" | "true"))
        .map(|triple| PathBuf::from(triple[0]))
        .collect())
}

fn nul_separated(bytes: &[u8]) -> Result<Vec<&str>> {
    let mut fields = Vec::new();
    for field in bytes.split(|byte| *byte == 0) {
        let text =
            std::str::from_utf8(field).map_err(|_| Fatal::one("a file name is not valid UTF-8"))?;
        fields.push(text);
    }
    // The output ends with a NUL, so the last field is empty.
    if fields.last().is_some_and(|last| last.is_empty()) {
        fields.pop();
    }
    Ok(fields)
}

/// Returns the path of the pre-commit hook that Git uses, as Git prints it: relative to
/// the current directory, or absolute.
pub(crate) fn hook_path() -> Result<PathBuf> {
    let output = git::run(
        Path::new("."),
        &["rev-parse", "--git-path", "hooks/pre-commit"],
        &[],
    )?;
    let text =
        String::from_utf8(output).map_err(|_| Fatal::one("the hook path is not valid UTF-8"))?;
    Ok(PathBuf::from(text.trim_end_matches(['\n', '\r'])))
}
