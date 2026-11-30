use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use super::pin::{self, Check};
use super::{pool, setup};
use crate::error::{Fatal, Result};
use crate::select::Selection;
use crate::tools::{Scope, Source};

const INSTALL_HELP: &str = "install mise with `curl https://mise.run | sh`. See \
                            https://mise.jdx.dev/getting-started.html";

/// Checks that mise starts, checks setup paths and `Project` pins, installs any missing
/// `Managed` tools with their runtime packages, and verifies `Project` tool versions.
///
/// Checking `mise ls --installed --json` once avoids spawning per-tool `mise install`
/// processes on warm caches. Uninstalled or nonexistent packages still go through
/// `mise install`, which fails with exit status 2.
pub(crate) fn prepare(selections: &[Selection<'_>], root: &Path) -> Result<()> {
    let (packages, runtimes, projects) = collect_sources(selections);
    let missing = setup::problems(selections, root);
    if packages.is_empty() && !projects {
        return if missing.is_empty() {
            Ok(())
        } else {
            Err(Fatal(missing))
        };
    }
    let installed = if packages.is_empty() {
        ensure_available("mise")?;
        HashSet::new()
    } else {
        installed_packages("mise")?
    };
    let checks = collect_project_checks(selections, root);
    let pin_problems = check_pins(&checks, root, missing);
    if !pin_problems.is_empty() {
        return Err(Fatal(pin_problems));
    }
    install_missing(packages, &runtimes, &installed)?;
    check_versions(&checks)
}

fn collect_sources<'a>(
    selections: &[Selection<'a>],
) -> (BTreeMap<Spec<'a>, Vec<Spec<'a>>>, BTreeSet<Spec<'a>>, bool) {
    let mut packages: BTreeMap<Spec<'a>, Vec<Spec<'a>>> = BTreeMap::new();
    let mut runtimes: BTreeSet<Spec<'a>> = BTreeSet::new();
    let mut projects = false;
    for selection in selections {
        match &selection.tool.source {
            Source::Managed {
                package,
                version,
                runtime,
            } => {
                let entry = packages.entry((*package, *version)).or_default();
                for package in *runtime {
                    let spec = (package.name, package.version);
                    runtimes.insert(spec);
                    if !entry.contains(&spec) {
                        entry.push(spec);
                    }
                }
            }
            Source::Project { .. } => projects = true,
            Source::BuiltIn(_) => {}
        }
    }
    (packages, runtimes, projects)
}

fn install_missing(
    packages: BTreeMap<Spec<'_>, Vec<Spec<'_>>>,
    runtimes: &BTreeSet<Spec<'_>>,
    installed: &HashSet<(String, String)>,
) -> Result<()> {
    let is_installed = |(package, version): Spec<'_>| {
        installed
            .iter()
            .any(|(name, ver)| name == package && ver == version)
    };
    let mut wave1: Vec<Vec<Spec<'_>>> = runtimes
        .iter()
        .copied()
        .filter(|spec| !is_installed(*spec))
        .map(|spec| vec![spec])
        .collect();
    let mut wave2: Vec<Vec<Spec<'_>>> = Vec::new();
    for (tool, mut needed) in packages {
        if runtimes.contains(&tool) || is_installed(tool) {
            continue;
        }
        if needed.is_empty() {
            wave1.push(vec![tool]);
        } else {
            needed.push(tool);
            wave2.push(needed);
        }
    }
    for step in [wave1, wave2] {
        if step.is_empty() {
            continue;
        }
        let problems = install_all(&step);
        if !problems.is_empty() {
            return Err(Fatal(problems));
        }
    }
    Ok(())
}

/// Queries `mise ls --installed --json` once in `temp_dir()`. Fails when mise cannot start;
/// falls back to an empty set if the JSON cannot be parsed so `mise install` still runs.
fn installed_packages(program: &str) -> Result<HashSet<(String, String)>> {
    let output = Command::new(program)
        .args(["ls", "--installed", "--json"])
        .current_dir(std::env::temp_dir())
        .output()
        .map_err(|error| Fatal::one(format!("cannot run {program}: {error}. {INSTALL_HELP}")))?;
    if !output.status.success() {
        return Ok(HashSet::new());
    }
    Ok(parse_installed(&String::from_utf8_lossy(&output.stdout)))
}

pub(crate) fn parse_installed(json: &str) -> HashSet<(String, String)> {
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(json) else {
        return HashSet::new();
    };
    let mut found = HashSet::new();
    for (package, entries) in map {
        let Some(entries) = entries.as_array() else {
            continue;
        };
        for entry in entries {
            if entry["installed"].as_bool() == Some(true)
                && let Some(version) = entry["version"].as_str()
            {
                found.insert((package.clone(), version.to_owned()));
            }
        }
    }
    found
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

fn collect_project_checks(selections: &[Selection<'_>], root: &Path) -> Vec<Check> {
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
    checks
}

/// Checks each unique `(directory, toolchain)` pin by querying `mise ls --current --json`
/// once per directory.
fn check_pins(checks: &[Check], root: &Path, mut problems: Vec<String>) -> Vec<String> {
    let mut by_dir: BTreeMap<PathBuf, Vec<&Check>> = BTreeMap::new();
    let mut pinned = BTreeSet::new();
    for check in checks {
        if pinned.insert((check.directory.clone(), check.toolchain)) {
            by_dir
                .entry(check.directory.clone())
                .or_default()
                .push(check);
        }
    }
    let groups: Vec<(PathBuf, Vec<&Check>)> = by_dir.into_iter().collect();
    for found in pool::map(&groups, pool::threads(), |(directory, list)| {
        pin::directory_pin_problems(directory, list, root)
    }) {
        problems.extend(found);
    }
    problems
}

fn check_versions(checks: &[Check]) -> Result<()> {
    let problems: Vec<String> = pool::map(checks, pool::threads(), pin::version_problem)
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
