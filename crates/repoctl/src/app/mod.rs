//! The commands.

#[cfg(test)]
mod tests;

use std::collections::{BTreeSet, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::cli::{self, Command};
use crate::config::Rendered;
use crate::error::Result;
use crate::exceptions::{self, Exceptions};
use crate::files::Commits;
use crate::report::{Output, Reporter, Status};
use crate::select::{Selection, select};
use crate::tools::{Coverage, ProjectCheck, Scope, Source, TOOLS, Tool, detected};
use crate::{config, files, hook, lints, python, run, tsconfig};

/// Runs the command in `args` and returns the exit status. Output goes to `out`.
pub(crate) fn run(args: &[String], out: &mut impl Output) -> Result<ExitCode> {
    match cli::parse(args)? {
        Command::Help => writeln!(out, "{}", cli::USAGE)?,
        Command::Version => writeln!(out, "repoctl {}", env!("CARGO_PKG_VERSION"))?,
        Command::Tools { all: true } => list_all(TOOLS, out)?,
        Command::Tools { all: false } => {
            let root = files::root()?;
            let inputs = Inputs::load(TOOLS, &root)?;
            list_selected(TOOLS, &root, &inputs.files, &inputs.exceptions, out)?;
        }
        Command::Check { staged } => {
            return Ok(exit_code(check(TOOLS, &files::root()?, staged, out)?));
        }
        Command::Fix => return Ok(exit_code(fix(TOOLS, &files::root()?, out)?)),
        Command::HookInstall => hook::install(out)?,
    }
    Ok(ExitCode::SUCCESS)
}

fn list_all(tools: &[Tool], out: &mut impl Write) -> Result<()> {
    for tool in tools {
        match &tool.source {
            Source::Managed {
                package,
                version,
                runtime,
            } => {
                writeln!(out, "{} {package} {version}", tool.name)?;
                for runtime in *runtime {
                    writeln!(
                        out,
                        "{}:{} {} {}",
                        tool.name, runtime.name, runtime.name, runtime.version
                    )?;
                }
            }
            Source::Project { pinned, .. } => {
                writeln!(out, "{} project", tool.name)?;
                for package in *pinned {
                    writeln!(
                        out,
                        "{}:{} {} {}",
                        tool.name, package.name, package.name, package.version
                    )?;
                }
            }
            Source::BuiltIn(_) => writeln!(out, "{}", tool.name)?,
        }
    }
    Ok(())
}

/// The full file list of the repository and the validated exception file.
struct Inputs {
    files: Vec<PathBuf>,
    exceptions: Exceptions,
}

impl Inputs {
    fn load(tools: &[Tool], root: &Path) -> Result<Self> {
        let listed = files::listed(root)?;
        let files = files::checked(root, &listed)?;
        let exceptions = exceptions::load(root)?;
        exceptions::validate(&exceptions, tools, &files, &listed)?;
        Ok(Self { files, exceptions })
    }
}

/// Renders the configs needed for `selections` and any tool referenced by `exceptions`.
fn render_configs(
    tools: &[Tool],
    selections: &[Selection<'_>],
    root: &Path,
    files: &[PathBuf],
    exceptions: &Exceptions,
) -> Result<Rendered> {
    let mut needed: HashSet<&'static str> = selections
        .iter()
        .map(|selection| selection.tool.name)
        .collect();
    for tool in tools {
        let referenced = exceptions.rules.iter().any(|rule| rule.tool == tool.name)
            || exceptions
                .allows
                .iter()
                .any(|allow| allow.tool == tool.name)
            || (tool.extension == Some(crate::tools::Extension::Words)
                && !exceptions.words.is_empty())
            || (tool.extension == Some(crate::tools::Extension::Licenses)
                && !exceptions.licenses.is_empty());
        if referenced {
            needed.insert(tool.name);
        }
    }
    let dependencies = if needed.contains("oxlint") {
        config::dependencies(root, files)
    } else {
        BTreeSet::new()
    };
    let python = if needed.contains("ruff") || needed.contains("ruff-format") {
        python::projects(root, files)
    } else {
        Vec::new()
    };
    config::render_selected(tools, Some(&needed), exceptions, &dependencies, &python)
}

fn list_selected(
    tools: &[Tool],
    root: &Path,
    files: &[PathBuf],
    exceptions: &Exceptions,
    out: &mut impl Write,
) -> Result<()> {
    for selection in select(tools, files, files, root, exceptions)? {
        let version = match &selection.tool.source {
            Source::Managed { version, .. } => version,
            Source::Project { .. } => "project",
            Source::BuiltIn(_) => "built in",
        };
        let (count, unit) = match selection.tool.scope {
            Scope::Directory { .. } => (selection.directories.len(), "directories"),
            _ => (selection.files.len(), "files"),
        };
        writeln!(
            out,
            "{}: {version}, {count} {unit} ({})",
            selection.tool.name,
            selection.matched.join(", ")
        )?;
    }
    for language in detected(files)? {
        for (category, coverage) in language.categories() {
            match coverage {
                Coverage::Tools(names) => {
                    writeln!(out, "{}: {category}: {}", language.name, names.join(", "))?;
                }
                Coverage::NotApplicable { reason } => {
                    writeln!(
                        out,
                        "{}: {category}: not applicable ({reason})",
                        language.name
                    )?;
                }
                Coverage::NotCovered { reason } => {
                    writeln!(out, "{}: {category}: not covered ({reason})", language.name)?;
                }
            }
        }
    }
    Ok(())
}

/// Runs the check command of each selected tool. Returns true when a check failed.
/// With no selected tool it prints nothing. With `staged`, the tools get the files of the
/// next commit. The drift check, the check for other config files, and `all_files` of
/// structlint use the full list, because they check the state of the repository.
fn check(tools: &[Tool], root: &Path, staged: bool, out: &mut impl Output) -> Result<bool> {
    check_inner(tools, root, staged, None, out)
}

fn check_inner(
    tools: &[Tool],
    root: &Path,
    staged: bool,
    prepared: Option<(&HashSet<&'static str>, &run::Environment)>,
    out: &mut impl Output,
) -> Result<bool> {
    let Inputs { files, exceptions } = Inputs::load(tools, root)?;
    let staged_files = if staged {
        Some(files::staged(root)?)
    } else {
        None
    };
    let all_selections = select(tools, &files, &files, root, &exceptions)?;
    if all_selections.is_empty() {
        return Ok(false);
    }
    let rendered = render_configs(tools, &all_selections, root, &files, &exceptions)?;
    let mut problems = config::check_drift(root, &all_selections, &rendered, &files);
    problems.extend(config::check_others(root, &all_selections, &files));
    problems.extend(config::stale::problems(&config::stale::find(
        root,
        tools,
        &all_selections,
        &files,
    )));
    let staged_selections;
    let selections = if let Some(listed) = &staged_files {
        staged_selections = select(tools, listed, &files, root, &exceptions)?;
        &staged_selections
    } else {
        &all_selections
    };
    let owned_env;
    let env = match prepared {
        Some((done, env)) if selections.iter().all(|s| done.contains(s.tool.name)) => env,
        _ => {
            owned_env = run::prepare(selections, root)?;
            &owned_env
        }
    };
    problems.extend(run_project_checks(root, selections, env)?);
    let scan = build_scan(staged, selections, root)?;
    let jobs = run::jobs(
        selections,
        run::Mode::Check,
        root,
        &files,
        run::limit(),
        &scan,
        env,
    )?;
    let mut totals = vec![0; selections.len()];
    for job in &jobs {
        totals[job.selection] += 1;
    }
    let mut reporter = Reporter::new(out, &problems, selections, &totals)?;
    let results = run::execute(jobs, run::threads(), |event| reporter.event(event))?;
    Ok(reporter.finish(&results)?)
}

fn build_scan(staged: bool, selections: &[Selection<'_>], root: &Path) -> Result<run::Scan> {
    if staged {
        return Ok(run::Scan::Staged);
    }
    let needs_history = selections
        .iter()
        .any(|selection| matches!(selection.tool.scope, Scope::Repository));
    let commits = if needs_history {
        files::commits(root)?
    } else {
        Commits::Empty
    };
    Ok(run::Scan::Full(commits))
}

fn run_project_checks(
    root: &Path,
    selections: &[Selection<'_>],
    env: &run::Environment,
) -> Result<Vec<String>> {
    let checks: Vec<&Selection<'_>> = selections
        .iter()
        .filter(|selection| selection.tool.project_check.is_some())
        .collect();
    let per_tool = run::map(&checks, run::threads(), |selection| {
        match selection.tool.project_check {
            Some(ProjectCheck::CargoLints) => lints::check(root, selection),
            Some(ProjectCheck::TsConfig) => tsconfig::check(root, selection, env),
            None => Ok(Vec::new()),
        }
    });
    let mut problems = Vec::new();
    for result in per_tool {
        problems.extend(result?);
    }
    Ok(problems)
}

/// Writes the generated files, runs the fix command of each selected tool (in parallel
/// across non-overlapping tools), and then runs `check`. Returns true when the check
/// failed. The output of the fix commands is not printed: the check prints what remains.
fn fix(tools: &[Tool], root: &Path, out: &mut impl Output) -> Result<bool> {
    let Inputs { files, exceptions } = Inputs::load(tools, root)?;
    let selections = select(tools, &files, &files, root, &exceptions)?;
    if selections.is_empty() {
        return Ok(false);
    }
    let rendered = render_configs(tools, &selections, root, &files, &exceptions)?;
    let env = run::prepare(&selections, root)?;
    config::stale::remove(root, &config::stale::find(root, tools, &selections, &files))?;
    config::write(root, &selections, &rendered, &files)?;
    fix_selected(&selections, root, &files, &env, out)?;
    let prepared: HashSet<&'static str> = selections.iter().map(|s| s.tool.name).collect();
    check_inner(tools, root, false, Some((&prepared, &env)), out)
}

fn fix_selected(
    selections: &[Selection<'_>],
    root: &Path,
    files: &[PathBuf],
    env: &run::Environment,
    out: &mut impl Output,
) -> Result<()> {
    let mut status = Status::new(out, selections);
    // No tool with a `Repository` scope can fix, so this scan is not used.
    let scan = run::Scan::Staged;
    let (formatters, others): (Vec<usize>, Vec<usize>) = selections
        .iter()
        .enumerate()
        .filter(|(_, selection)| selection.tool.fix.is_some())
        .map(|(index, _)| index)
        .partition(|&index| formats_selected(&selections[index]));
    // Run lint/dead-code fixers first, then formatters once so lint fixes leave no drift.
    run_fix_waves(&others, selections, root, files, &scan, env, &mut status)?;
    run_fix_waves(
        &formatters,
        selections,
        root,
        files,
        &scan,
        env,
        &mut status,
    )?;
    Ok(status.finish()?)
}

/// Whether `selection` runs a formatter on at least one of its selected files.
/// Biome formats CSS only (its JSON formatter is disabled), so JSON-only runs need no
/// second formatting pass.
fn formats_selected(selection: &Selection<'_>) -> bool {
    let name = selection.tool.name;
    if name == "biome" {
        return selection
            .files
            .iter()
            .any(|file| file.extension().is_some_and(|ext| ext == "css"));
    }
    crate::tools::formatter(name)
}

/// Groups fixer selections into waves whose file sets do not overlap, then runs each wave
/// in parallel while preserving table order for any overlapping tools.
fn run_fix_waves(
    indices: &[usize],
    selections: &[Selection<'_>],
    root: &Path,
    files: &[PathBuf],
    scan: &run::Scan,
    env: &run::Environment,
    status: &mut Status<'_, impl Output>,
) -> Result<()> {
    let mut waves: Vec<Vec<usize>> = Vec::new();
    for &index in indices {
        let overlaps = waves.last().is_some_and(|wave| {
            wave.iter()
                .any(|&other| selections_overlap(&selections[other], &selections[index]))
        });
        if overlaps || waves.is_empty() {
            waves.push(vec![index]);
        } else if let Some(wave) = waves.last_mut() {
            wave.push(index);
        }
    }
    let limit = run::limit();
    for wave in waves {
        let mut jobs = Vec::new();
        for index in wave {
            let mut single = run::jobs(
                &selections[index..=index],
                run::Mode::Fix,
                root,
                files,
                limit,
                scan,
                env,
            )?;
            for job in &mut single {
                job.selection = index;
            }
            jobs.extend(single);
        }
        run::execute(jobs, run::threads(), |event| status.event(event))?;
    }
    Ok(())
}

fn selections_overlap(left: &Selection<'_>, right: &Selection<'_>) -> bool {
    match (&left.tool.scope, &right.tool.scope) {
        (Scope::Files, Scope::Files) => {
            let set: HashSet<&Path> = left.files.iter().map(PathBuf::as_path).collect();
            right.files.iter().any(|file| set.contains(file.as_path()))
        }
        (Scope::Files, Scope::Directory { .. }) => files_in_dirs(&left.files, &right.directories),
        (Scope::Directory { .. }, Scope::Files) => files_in_dirs(&right.files, &left.directories),
        (Scope::Directory { .. }, Scope::Directory { .. }) => {
            dirs_overlap(&left.directories, &right.directories)
        }
        _ => true,
    }
}

fn files_in_dirs(files: &[PathBuf], directories: &[PathBuf]) -> bool {
    directories
        .iter()
        .any(|dir| dir.as_os_str().is_empty() || files.iter().any(|file| file.starts_with(dir)))
}

fn dirs_overlap(left: &[PathBuf], right: &[PathBuf]) -> bool {
    left.iter().any(|a| {
        right.iter().any(|b| {
            a.as_os_str().is_empty()
                || b.as_os_str().is_empty()
                || a.starts_with(b)
                || b.starts_with(a)
        })
    })
}

const fn exit_code(failed: bool) -> ExitCode {
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
