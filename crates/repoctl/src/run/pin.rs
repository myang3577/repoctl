use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use super::resolve_program;

/// One check of a `Project` tool in one working directory.
pub(super) struct Check {
    pub(super) directory: PathBuf,
    pub(super) toolchain: &'static str,
    pub(super) install_hint: &'static str,
    pub(super) version: &'static [&'static str],
}

/// Returns true when `entries` has an entry whose `source.path` is a `mise.toml` inside
/// `canonical_root`.
fn entries_pinned(entries: &[Value], canonical_root: &Path) -> bool {
    entries.iter().any(|entry| {
        entry["source"]["path"]
            .as_str()
            .map(Path::new)
            .is_some_and(|path| {
                path.file_name().is_some_and(|name| name == "mise.toml")
                    && fs::canonicalize(path).is_ok_and(|path| path.starts_with(canonical_root))
            })
    })
}

/// Returns true when the output of `mise ls --current --json <tool>` has an entry whose
/// `source.path` is a file `mise.toml` inside `root`. The paths are compared after
/// `canonicalize`, so that `/var` and `/private/var` on macOS are equal.
#[cfg(test)]
pub(super) fn is_pinned(json: &str, root: &Path) -> Result<bool, String> {
    let entries: Value = serde_json::from_str(json).map_err(|error| error.to_string())?;
    let Some(entries) = entries.as_array() else {
        return Err("the output is not a JSON array".to_owned());
    };
    let root = fs::canonicalize(root).map_err(|error| format!("{}: {error}", root.display()))?;
    Ok(entries_pinned(entries, &root))
}

/// Checks all toolchains needed in `directory` with a single `mise ls --current --json`
/// call. Returns one problem per missing pin, or one error if `mise` fails.
pub(super) fn directory_pin_problems(
    directory: &Path,
    checks: &[&Check],
    root: &Path,
) -> Vec<String> {
    let output = match Command::new("mise")
        .args(["ls", "--current", "--json"])
        .current_dir(directory)
        .output()
    {
        Ok(output) => output,
        Err(error) => return vec![format!("cannot run mise: {error}")],
    };
    let shown = directory.display();
    if !output.status.success() {
        return vec![format!(
            "`mise ls --current --json` failed in {shown}:\n{}",
            String::from_utf8_lossy(&output.stderr).trim_end()
        )];
    }
    let map = match serde_json::from_slice::<Value>(&output.stdout) {
        Ok(Value::Object(map)) => map,
        Ok(_) => {
            return vec![format!(
                "cannot read the output of `mise ls --current --json` in {shown}: the output is \
                 not a JSON object"
            )];
        }
        Err(error) => {
            return vec![format!(
                "cannot read the output of `mise ls --current --json` in {shown}: {error}"
            )];
        }
    };
    let canonical_root = match fs::canonicalize(root) {
        Ok(path) => path,
        Err(error) => return vec![format!("{}: {error}", root.display())],
    };
    let mut problems = Vec::new();
    for check in checks {
        let pinned = map
            .get(check.toolchain)
            .and_then(Value::as_array)
            .is_some_and(|entries| entries_pinned(entries, &canonical_root));
        if !pinned {
            problems.push(format!(
                "the project does not pin `{}` in a mise.toml inside the repository (in \
                 {shown}). {}",
                check.toolchain, check.install_hint
            ));
        }
    }
    problems
}

/// Runs the version command using the resolved project environment when available, or
/// through `mise x --` as fallback. Returns the problem, if any.
pub(super) fn version_problem(
    check: &Check,
    project_env: Option<&[(String, OsString)]>,
) -> Option<String> {
    let shown = check.directory.display();
    let command = check.version.join(" ");
    let mut process = match (project_env, check.version.split_first()) {
        (Some(env), Some((program, args))) if !env.is_empty() => {
            let executable = resolve_program(program.as_ref(), env);
            let mut cmd = Command::new(executable);
            cmd.args(args)
                .envs(env.iter().map(|(name, value)| (name, value)));
            cmd
        }
        _ => {
            let mut cmd = Command::new("mise");
            cmd.args(["x", "--"]).args(check.version);
            cmd
        }
    };
    match process.current_dir(&check.directory).output() {
        Ok(output) if output.status.success() => None,
        Ok(output) => Some(format!(
            "`{command}` failed in {shown}:\n{}\n{}",
            String::from_utf8_lossy(&output.stderr).trim_end(),
            check.install_hint
        )),
        Err(error) => Some(format!("cannot run {command}: {error}")),
    }
}
