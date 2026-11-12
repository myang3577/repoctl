use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use super::pin::{self, Check};
use super::{pool, setup};
use crate::error::{Fatal, Result};
use crate::select::Selection;
use crate::tools::{Scope, Source};

const INSTALL_HELP: &str = "install mise with `curl https://mise.run | sh`. See \
                            https://mise.jdx.dev/getting-started.html";

/// Checks that mise starts, installs each `Managed` tool of the selections with its
/// runtime packages, checks the setup paths, and checks the pin and the version of each
/// `Project` tool. The setup paths and the pins are one step, because a version command
/// can need a setup path. All problems of one step are reported together.
///
/// `mise x` cannot tell a failed install from a failed tool, and it runs a tool of the same
/// name from `PATH` for a package that does not exist. Thus the install is a separate step.
pub(crate) fn prepare(selections: &[Selection<'_>], root: &Path) -> Result<()> {
    // Each tool with its runtime packages.
    let mut packages: BTreeMap<Spec<'_>, Vec<Spec<'_>>> = BTreeMap::new();
    let mut runtimes: BTreeSet<Spec<'_>> = BTreeSet::new();
    let mut projects = false;
    for selection in selections {
        match &selection.tool.source {
            Source::Managed {
                package,
                version,
                runtime,
            } => {
                let needed: Vec<Spec<'_>> = runtime
                    .iter()
                    .map(|package| (package.name, package.version))
                    .collect();
                runtimes.extend(needed.iter().copied());
                packages.insert((*package, *version), needed);
            }
            Source::Project { .. } => projects = true,
            Source::BuiltIn(_) => {}
        }
    }
    let missing = setup::problems(selections, root);
    if packages.is_empty() && !projects {
        return if missing.is_empty() {
            Ok(())
        } else {
            Err(Fatal(missing))
        };
    }
    ensure_available("mise")?;
    // The runtime packages come first, so that parallel installs do not race. Then each
    // tool is installed with its runtime packages in one command: mise does not activate
    // a runtime that no config names, and a `pipx:` tool needs uv to install.
    let runtimes: Vec<Vec<Spec<'_>>> = runtimes.into_iter().map(|spec| vec![spec]).collect();
    let tools: Vec<Vec<Spec<'_>>> = packages
        .into_iter()
        .filter(|(tool, _)| !runtimes.iter().any(|spec| spec[0] == *tool))
        .map(|(tool, mut needed)| {
            needed.push(tool);
            needed
        })
        .collect();
    for step in [runtimes, tools] {
        let problems = install_all(&step);
        if !problems.is_empty() {
            return Err(Fatal(problems));
        }
    }
    check_projects(selections, root, missing)
}

/// A package name and an exact version.
type Spec<'a> = (&'a str, &'a str);

/// Installs each group in parallel, a group in one command. Returns the problems.
fn install_all(groups: &[Vec<Spec<'_>>]) -> Vec<String> {
    // The system temporary directory has no `mise.toml`, so a project config that is not
    // trusted cannot make the install fail.
    let directory = std::env::temp_dir();
    pool::map(groups, pool::threads(), |group| {
        install("mise", &directory, group)
    })
    .into_iter()
    .flatten()
    .collect()
}

/// The working directories of a selection.
pub(super) fn directories(selection: &Selection<'_>, root: &Path) -> Vec<PathBuf> {
    match selection.tool.scope {
        Scope::Directory { .. } => selection
            .directories
            .iter()
            .map(|directory| root.join(directory))
            .collect(),
        _ => vec![root.to_path_buf()],
    }
}

/// The pin check runs one time for each toolchain and directory, and the version check one
/// time for each version command and directory.
fn check_projects(selections: &[Selection<'_>], root: &Path, missing: Vec<String>) -> Result<()> {
    let mut checks: Vec<Check> = Vec::new();
    for selection in selections {
        let Source::Project {
            toolchain,
            install_hint,
            version,
            ..
        } = &selection.tool.source
        else {
            continue;
        };
        for directory in directories(selection, root) {
            checks.push(Check {
                directory,
                toolchain,
                install_hint,
                version,
            });
        }
    }
    let mut seen = BTreeSet::new();
    checks.retain(|check| seen.insert((check.directory.clone(), check.toolchain, check.version)));
    let mut pinned = BTreeSet::new();
    let pins: Vec<&Check> = checks
        .iter()
        .filter(|check| pinned.insert((check.directory.clone(), check.toolchain)))
        .collect();
    let mut problems = missing;
    problems.extend(
        pool::map(&pins, pool::threads(), |check| {
            pin::pin_problem(check, root)
        })
        .into_iter()
        .flatten(),
    );
    if !problems.is_empty() {
        return Err(Fatal(problems));
    }
    let problems: Vec<String> = pool::map(&checks, pool::threads(), pin::version_problem)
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

/// The arguments of `mise install` for the packages.
pub(crate) fn install_args(packages: &[Spec<'_>]) -> Vec<String> {
    let mut args = vec!["install".to_owned()];
    args.extend(
        packages
            .iter()
            .map(|(package, version)| format!("{package}@{version}")),
    );
    args
}

/// Installs the packages in one command. Returns the problem, if any.
pub(crate) fn install(program: &str, directory: &Path, packages: &[Spec<'_>]) -> Option<String> {
    let args = install_args(packages);
    let names = args[1..].join(" ");
    match Command::new(program)
        .args(&args)
        .current_dir(directory)
        .output()
    {
        Ok(output) if output.status.success() => None,
        Ok(output) => Some(format!(
            "cannot install {names}:\n{}",
            String::from_utf8_lossy(&output.stderr).trim_end()
        )),
        Err(error) => Some(format!("cannot run {program}: {error}")),
    }
}
