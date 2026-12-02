use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ffi::OsString;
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

/// Resolved `mise` environments so jobs run tool binaries directly instead of spawning
/// `mise x` for every tool invocation.
#[derive(Default)]
pub(crate) struct Environment {
    /// Environment variables for `Source::Managed` tools.
    pub(super) managed: Vec<(String, OsString)>,
    /// Environment variables per working directory for `Source::Project` tools.
    pub(super) project: HashMap<PathBuf, Vec<(String, OsString)>>,
}

impl Environment {
    /// Returns the resolved environment for a `Source::Project` working directory, if any.
    pub(crate) fn project(&self, directory: &Path) -> Option<&[(String, OsString)]> {
        self.project
            .get(directory)
            .filter(|vars| !vars.is_empty())
            .map(Vec::as_slice)
    }
}

/// Checks that mise starts, checks setup paths and `Project` pins, installs any missing
/// `Managed` tools with their runtime packages, resolves `mise` environments once, and
/// verifies `Project` tool versions.
///
/// Checking `mise ls --installed --json` once avoids spawning per-tool `mise install`
/// processes on warm caches. Uninstalled or nonexistent packages still go through
/// `mise install`, which fails with exit status 2.
pub(crate) fn prepare(selections: &[Selection<'_>], root: &Path) -> Result<Environment> {
    let (packages, runtimes, projects) = collect_sources(selections);
    let missing = setup::problems(selections, root);
    if packages.is_empty() && !projects {
        return if missing.is_empty() {
            Ok(Environment::default())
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
    let managed_specs = collect_managed_specs(&packages, &runtimes);
    install_missing(&packages, &runtimes, &installed)?;
    let env = resolve_environments(&managed_specs, &checks);
    check_versions(&checks, &env)?;
    Ok(env)
}

fn collect_managed_specs<'a>(
    packages: &BTreeMap<Spec<'a>, Vec<Spec<'a>>>,
    runtimes: &BTreeSet<Spec<'a>>,
) -> Vec<Spec<'a>> {
    let mut specs: BTreeSet<Spec<'a>> = runtimes.iter().copied().collect();
    specs.extend(packages.keys().copied());
    specs.into_iter().collect()
}

fn resolve_environments(managed_specs: &[Spec<'_>], checks: &[Check]) -> Environment {
    let managed = if managed_specs.is_empty() {
        Vec::new()
    } else {
        query_env(&std::env::temp_dir(), managed_specs)
    };
    let dirs: Vec<PathBuf> = checks
        .iter()
        .map(|check| check.directory.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let resolved = pool::map(&dirs, pool::threads(), |dir| query_env(dir, &[]));
    let project = dirs.into_iter().zip(resolved).collect();
    Environment { managed, project }
}

/// Queries `mise env --json` once for `directory` (and optional `specs`). Returns empty on
/// failure so callers fall back to `mise x`.
fn query_env(directory: &Path, specs: &[Spec<'_>]) -> Vec<(String, OsString)> {
    let mut command = Command::new("mise");
    command.args(["env", "--json"]).current_dir(directory);
    for (package, version) in specs {
        command.arg(format!("{package}@{version}"));
    }
    let Ok(output) = command.output() else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    parse_env(&output.stdout)
}

pub(crate) fn parse_env(json: &[u8]) -> Vec<(String, OsString)> {
    let Ok(Value::Object(map)) = serde_json::from_slice::<Value>(json) else {
        return Vec::new();
    };
    map.into_iter()
        .filter_map(|(key, value)| value.as_str().map(|text| (key, OsString::from(text))))
        .collect()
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
    packages: &BTreeMap<Spec<'_>, Vec<Spec<'_>>>,
    runtimes: &BTreeSet<Spec<'_>>,
    installed: &HashSet<(String, String)>,
) -> Result<()> {
    if install_waves(packages, runtimes, installed).is_empty() {
        return Ok(());
    }
    // Concurrent `mise install` processes race when rebuilding runtime symlinks.
    let _guard = acquire_install_lock(&lock_path())?;
    let installed = installed_packages("mise")?;
    // The system temporary directory has no `mise.toml`, so an untrusted project config cannot
    // make the install fail.
    let directory = std::env::temp_dir();
    for wave in install_waves(packages, runtimes, &installed) {
        let problems = install_all(&directory, &wave);
        if !problems.is_empty() {
            return Err(Fatal(problems));
        }
    }
    Ok(())
}

/// Groups missing packages into sequential install waves: wave 1 installs missing runtimes and
/// standalone tools in one batch; wave 2 groups runtime-dependent tools by their runtime list.
pub(crate) fn install_waves<'a>(
    packages: &BTreeMap<Spec<'a>, Vec<Spec<'a>>>,
    runtimes: &BTreeSet<Spec<'a>>,
    installed: &HashSet<(String, String)>,
) -> Vec<Vec<Vec<Spec<'a>>>> {
    let is_installed = |(package, version): Spec<'_>| {
        installed
            .iter()
            .any(|(name, ver)| name == package && ver == version)
    };
    let mut first: Vec<Spec<'a>> = runtimes
        .iter()
        .copied()
        .filter(|spec| !is_installed(*spec))
        .collect();
    let mut dependent: BTreeMap<&[Spec<'a>], Vec<Spec<'a>>> = BTreeMap::new();
    for (&tool, needed) in packages {
        if runtimes.contains(&tool) || is_installed(tool) {
            continue;
        }
        if needed.is_empty() {
            first.push(tool);
        } else {
            dependent.entry(needed.as_slice()).or_default().push(tool);
        }
    }
    let mut waves = Vec::new();
    if !first.is_empty() {
        waves.push(vec![first]);
    }
    let second: Vec<Vec<Spec<'a>>> = dependent
        .into_iter()
        .map(|(needed, tools)| {
            let mut group = needed.to_vec();
            group.extend(tools);
            group
        })
        .collect();
    if !second.is_empty() {
        waves.push(second);
    }
    waves
}

/// Returns the lock file path for the active mise data directory.
pub(crate) fn lock_path_from(
    mise_data_dir: Option<OsString>,
    xdg_data_home: Option<OsString>,
    home: Option<OsString>,
) -> PathBuf {
    let non_empty = |value: Option<OsString>| value.filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = non_empty(mise_data_dir)
        .or_else(|| non_empty(xdg_data_home).map(|dir| dir.join("mise")))
        .or_else(|| non_empty(home).map(|dir| dir.join(".local/share/mise")))
        .unwrap_or_else(std::env::temp_dir);
    base.join(".repoctl-install.lock")
}

fn lock_path() -> PathBuf {
    lock_path_from(
        std::env::var_os("MISE_DATA_DIR"),
        std::env::var_os("XDG_DATA_HOME"),
        std::env::var_os("HOME"),
    )
}

/// Acquires an exclusive cross-process lock on `path`, creating parent directories if needed.
pub(crate) fn acquire_install_lock(path: &Path) -> Result<std::fs::File> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| {
            Fatal::one(format!(
                "cannot create lock directory {}: {error}",
                parent.display()
            ))
        })?;
    }
    let file = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(path)
        .map_err(|error| {
            Fatal::one(format!("cannot open lock file {}: {error}", path.display()))
        })?;
    file.lock()
        .map_err(|error| Fatal::one(format!("cannot lock {}: {error}", path.display())))?;
    Ok(file)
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

/// Installs each group sequentially so concurrent `mise install` processes cannot race.
fn install_all(directory: &Path, groups: &[Vec<Spec<'_>>]) -> Vec<String> {
    groups
        .iter()
        .filter_map(|group| install("mise", directory, group))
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

fn check_versions(checks: &[Check], env: &Environment) -> Result<()> {
    let problems: Vec<String> = pool::map(checks, pool::threads(), |check| {
        pin::version_problem(check, env.project(&check.directory))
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
