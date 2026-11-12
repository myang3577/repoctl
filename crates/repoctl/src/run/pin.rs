use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// One check of a `Project` tool in one working directory.
pub(super) struct Check {
    pub(super) directory: PathBuf,
    pub(super) toolchain: &'static str,
    pub(super) install_hint: &'static str,
    pub(super) version: &'static [&'static str],
}

/// Returns true when the output of `mise ls --current --json` has an entry whose
/// `source.path` is a file `mise.toml` inside `root`. The paths are compared after
/// `canonicalize`, so that `/var` and `/private/var` on macOS, and the forms of a
/// Windows path, are equal.
pub(super) fn is_pinned(json: &str, root: &Path) -> Result<bool, String> {
    let entries: Value = serde_json::from_str(json).map_err(|error| error.to_string())?;
    let Some(entries) = entries.as_array() else {
        return Err("the output is not a JSON array".to_owned());
    };
    let root = fs::canonicalize(root).map_err(|error| format!("{}: {error}", root.display()))?;
    Ok(entries.iter().any(|entry| {
        entry["source"]["path"]
            .as_str()
            .map(Path::new)
            .is_some_and(|path| {
                path.file_name().is_some_and(|name| name == "mise.toml")
                    && fs::canonicalize(path).is_ok_and(|path| path.starts_with(&root))
            })
    }))
}

/// Checks the pin of the toolchain in the directory. Returns the problem, if any.
pub(super) fn pin_problem(check: &Check, root: &Path) -> Option<String> {
    let output = match Command::new("mise")
        .args(["ls", "--current", "--json", check.toolchain])
        .current_dir(&check.directory)
        .output()
    {
        Ok(output) => output,
        Err(error) => return Some(format!("cannot run mise: {error}")),
    };
    let shown = check.directory.display();
    if !output.status.success() {
        return Some(format!(
            "`mise ls --current --json {}` failed in {shown}:\n{}",
            check.toolchain,
            String::from_utf8_lossy(&output.stderr).trim_end()
        ));
    }
    match is_pinned(&String::from_utf8_lossy(&output.stdout), root) {
        Ok(true) => None,
        Ok(false) => Some(format!(
            "the project does not pin `{}` in a mise.toml inside the repository (in {shown}). {}",
            check.toolchain, check.install_hint
        )),
        Err(error) => Some(format!(
            "cannot read the output of `mise ls --current --json {}` in {shown}: {error}",
            check.toolchain
        )),
    }
}

/// Runs the version command through `mise x --`. Returns the problem, if any.
pub(super) fn version_problem(check: &Check) -> Option<String> {
    let shown = check.directory.display();
    let command = check.version.join(" ");
    match Command::new("mise")
        .args(["x", "--"])
        .args(check.version)
        .current_dir(&check.directory)
        .output()
    {
        Ok(output) if output.status.success() => None,
        Ok(output) => Some(format!(
            "`{command}` failed in {shown}:\n{}\n{}",
            String::from_utf8_lossy(&output.stderr).trim_end(),
            check.install_hint
        )),
        Err(error) => Some(format!("cannot run mise: {error}")),
    }
}
