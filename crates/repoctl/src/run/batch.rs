use std::path::PathBuf;

/// The size limit of a command line with its environment. macOS allows 1 MiB, and Linux more.
/// The rest is a reserve for the variables that a tool or its launcher adds.
const LIMIT: usize = 960 * 1024;

/// The NUL after a string, and the pointer to it. The kernel counts both.
const OVERHEAD: usize = 1 + size_of::<usize>();

/// The size that one argument uses on a command line.
pub(crate) fn cost(argument: &std::ffi::OsStr) -> usize {
    argument.len() + OVERHEAD
}

/// The size limit of the arguments. The environment shares their space, so its size is
/// subtracted.
pub(crate) fn limit() -> usize {
    let environment: usize = std::env::vars_os()
        // Each variable also has an equals sign.
        .map(|(name, value)| cost(&name) + 1 + value.len())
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
