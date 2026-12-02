//! The check of the compiler options of each `tsconfig.json` (design `## Settings`, item 6).

#[cfg(test)]
mod tests;

use std::path::Path;
use std::process::Command;

use serde_json::Value;

use crate::error::{Fatal, Result};
use crate::run;
use crate::select::Selection;

/// The compiler options that repoctl requires.
const REQUIRED: &str = include_str!("../tools/configs/tsconfig.repoctl.json");

/// Runs `tsc --showConfig` in each directory of the selection. Returns one problem for
/// each required option that is missing or that has another value, and for each directory
/// where the command fails. `tsc` does not expand `strict`, so the key itself is compared.
pub(crate) fn check(
    root: &Path,
    selection: &Selection<'_>,
    env: &run::Environment,
) -> Result<Vec<String>> {
    check_with(root, selection, |directory| {
        show_config(directory, env.project(directory))
    })
}

/// `show` returns the stdout of `tsc --showConfig` for a directory, or the problem.
fn check_with(
    root: &Path,
    selection: &Selection<'_>,
    show: impl Fn(&Path) -> std::result::Result<Vec<u8>, String> + Sync,
) -> Result<Vec<String>> {
    let required: Value = serde_json::from_str(REQUIRED)
        .map_err(|error| Fatal::one(format!("the embedded tsconfig is invalid: {error}")))?;
    let per_dir = run::map(&selection.directories, run::threads(), |directory| {
        let shown = directory.join("tsconfig.json").display().to_string();
        let actual = show(&root.join(directory)).and_then(|stdout| {
            serde_json::from_slice::<Value>(&stdout)
                .map_err(|error| format!("cannot read the output of `tsc --showConfig`: {error}"))
        });
        match actual {
            Ok(actual) => compare(&shown, &required, &actual),
            Err(problem) => vec![format!("{shown}: {problem}")],
        }
    });
    Ok(per_dir.into_iter().flatten().collect())
}

fn compare(shown: &str, required: &Value, actual: &Value) -> Vec<String> {
    let mut problems = Vec::new();
    let options = required["compilerOptions"]
        .as_object()
        .into_iter()
        .flatten();
    for (name, expected) in options {
        match actual["compilerOptions"].get(name) {
            Some(found) if found == expected => {}
            Some(found) => problems.push(format!(
                "{shown}: `compilerOptions.{name}` is {found}, and repoctl requires {expected}."
            )),
            None => problems.push(format!(
                "{shown}: `compilerOptions.{name}` is missing, and repoctl requires {expected}."
            )),
        }
    }
    problems
}

fn show_config(
    directory: &Path,
    project_env: Option<&[(String, std::ffi::OsString)]>,
) -> std::result::Result<Vec<u8>, String> {
    let mut command = if let Some(env) = project_env {
        let executable = run::resolve_program("npx".as_ref(), env);
        let mut cmd = Command::new(executable);
        cmd.args(["--no", "--", "tsc", "--showConfig"])
            .envs(env.iter().map(|(name, value)| (name, value)));
        cmd
    } else {
        let mut cmd = Command::new("mise");
        cmd.args(["x", "--", "npx", "--no", "--", "tsc", "--showConfig"]);
        cmd
    };
    let output = command
        .current_dir(directory)
        .output()
        .map_err(|error| format!("cannot run tsc: {error}"))?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(format!(
            "`tsc --showConfig` failed:\n{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr).trim_end()
        ))
    }
}
