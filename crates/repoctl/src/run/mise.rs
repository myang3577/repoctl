use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

use super::pool;
use crate::error::{Fatal, Result};
use crate::select::Selection;
use crate::tools::Source;

const INSTALL_HELP: &str = "install mise with `curl https://mise.run | sh`. See \
                            https://mise.jdx.dev/getting-started.html";

/// Checks that mise starts, and installs each `Managed` tool of the selections. All
/// problems are reported together. `mise x` cannot tell a failed install from a failed
/// tool, and it runs a tool of the same name from `PATH` for a package that does not
/// exist. Thus the install is a separate step.
pub(crate) fn prepare(selections: &[Selection<'_>]) -> Result<()> {
    let packages: BTreeSet<(&str, &str)> = selections
        .iter()
        .filter_map(|selection| match &selection.tool.source {
            Source::Managed { package, version } => Some((*package, *version)),
            Source::BuiltIn(_) => None,
        })
        .collect();
    if packages.is_empty() {
        return Ok(());
    }
    ensure_available("mise")?;
    let packages: Vec<(&str, &str)> = packages.into_iter().collect();
    // The system temporary directory has no `mise.toml`, so a project config that is not
    // trusted cannot make the install fail.
    let directory = std::env::temp_dir();
    let problems: Vec<String> = pool::map(&packages, pool::threads(), |(package, version)| {
        install("mise", &directory, package, version)
    })
    .into_iter()
    .flatten()
    .collect();
    if problems.is_empty() {
        Ok(())
    } else {
        Err(Fatal(problems))
    }
}

/// Checks that `program` starts.
pub(crate) fn ensure_available(program: &str) -> Result<()> {
    Command::new(program)
        .arg("--version")
        .output()
        .map(|_| ())
        .map_err(|error| Fatal::one(format!("cannot run {program}: {error}. {INSTALL_HELP}")))
}

/// Installs one package. Returns the problem, if any.
pub(crate) fn install(
    program: &str,
    directory: &Path,
    package: &str,
    version: &str,
) -> Option<String> {
    let name = format!("{package}@{version}");
    match Command::new(program)
        .args(["install", &name])
        .current_dir(directory)
        .output()
    {
        Ok(output) if output.status.success() => None,
        Ok(output) => Some(format!(
            "cannot install {name}:\n{}",
            String::from_utf8_lossy(&output.stderr).trim_end()
        )),
        Err(error) => Some(format!("cannot run {program}: {error}")),
    }
}
