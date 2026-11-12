use std::path::PathBuf;

/// The most characters on a Windows command line is 32,767. Other platforms allow
/// more, but one limit for all of them keeps the batches the same.
#[cfg(windows)]
const LIMIT: usize = 32_000;
#[cfg(not(windows))]
const LIMIT: usize = 256 * 1024;

/// The characters that one argument uses: its length, and the quotes and the separator.
pub(crate) fn cost(argument: &std::ffi::OsStr) -> usize {
    argument.len() + 3
}

/// The size limit of a command line on this platform. On Unix the environment shares
/// the space of the arguments, so its size is subtracted.
pub(crate) fn limit() -> usize {
    if cfg!(windows) {
        return LIMIT;
    }
    let environment: usize = std::env::vars_os()
        .map(|(name, value)| name.len() + value.len() + 2)
        .sum();
    LIMIT.saturating_sub(environment)
}

/// Splits `files` in order into batches, so that `fixed` plus the cost of the files of
/// one batch is not more than `limit`. `extra` is the size of the prefix of each file. A
/// batch has at least one file.
pub(crate) fn split(
    fixed: usize,
    extra: usize,
    files: &[PathBuf],
    limit: usize,
) -> Vec<&[PathBuf]> {
    let mut batches = Vec::new();
    let mut start = 0;
    let mut used = fixed;
    for (index, file) in files.iter().enumerate() {
        let size = cost(file.as_os_str()) + extra;
        if index > start && used + size > limit {
            batches.push(&files[start..index]);
            start = index;
            used = fixed;
        }
        used += size;
    }
    if start < files.len() {
        batches.push(&files[start..]);
    }
    batches
}
