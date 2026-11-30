//! The tool table.

#[cfg(test)]
pub(crate) mod fixtures;
mod languages;
mod table;

#[cfg(test)]
mod languages_tests;
#[cfg(test)]
mod python_tests;
#[cfg(test)]
mod tests;

pub(crate) use languages::{Coverage, detected};
pub(crate) use table::TOOLS;

use globset::{Glob, GlobSet, GlobSetBuilder};

use crate::error::{Fatal, Result};

/// Compiles `globs` into a `GlobSet`, prefixing errors with `context`.
pub(crate) fn compile_globs(globs: &[&str], context: &str) -> Result<GlobSet> {
    let invalid = |error: globset::Error| Fatal::one(format!("{context}: {error}"));
    let mut builder = GlobSetBuilder::new();
    for glob in globs {
        builder.add(Glob::new(glob).map_err(invalid)?);
    }
    builder.build().map_err(invalid)
}

/// Compiles `globs` and optional `excludes` (returning `None` when `excludes` is empty).
pub(crate) fn compile_pair(
    globs: &[&str],
    excludes: &[&str],
    context: &str,
) -> Result<(GlobSet, Option<GlobSet>)> {
    let include = compile_globs(globs, context)?;
    let exclude = (!excludes.is_empty())
        .then(|| compile_globs(excludes, context))
        .transpose()?;
    Ok((include, exclude))
}

/// Returns a cached list of compiled `(globs, excludes)` pairs, initializing it once on
/// first call.
pub(crate) fn cached_pairs<T>(
    cache: &'static std::sync::OnceLock<Vec<(GlobSet, Option<GlobSet>)>>,
    items: &[T],
    build: impl Fn(&T) -> Result<(GlobSet, Option<GlobSet>)>,
) -> Result<&'static [(GlobSet, Option<GlobSet>)]> {
    if let Some(cached) = cache.get() {
        return Ok(cached);
    }
    let mut compiled = Vec::with_capacity(items.len());
    for item in items {
        compiled.push(build(item)?);
    }
    Ok(cache.get_or_init(|| compiled))
}

/// Whether the language table assigns `name` to formatting.
pub(crate) fn formatter(name: &str) -> bool {
    languages::LANGUAGES
        .iter()
        .any(|language| matches!(&language.format, Coverage::Tools(names) if names.contains(&name)))
}

/// The lock files that a package manager writes. They match the globs of the data languages,
/// but only the dependency audit reads them.
pub(crate) const LOCK_FILES: &[&str] = &[
    "**/package-lock.json",
    "**/npm-shrinkwrap.json",
    "**/pnpm-lock.yaml",
];

/// The GitHub Actions workflow files.
pub(crate) const WORKFLOWS: &[&str] = &[".github/workflows/*.yml", ".github/workflows/*.yaml"];

/// The placeholder in a command that repoctl replaces with the config flag and path.
pub(crate) const CONFIG: &str = "{config}";

/// One tool that repoctl can run.
pub(crate) struct Tool {
    /// The name in headers and in the summary, such as "ruff".
    pub(crate) name: &'static str,
    /// Where the executable comes from.
    pub(crate) source: Source,
    /// Files that select the tool and that it checks, such as "**/*.py".
    pub(crate) globs: &'static [&'static str],
    /// Files that match `globs` but that the tool does not check, such as the lock files that
    /// a package manager writes.
    pub(crate) excludes: &'static [&'static str],
    /// How the tool gets its files.
    pub(crate) scope: Scope,
    /// Text before each file argument. markdownlint-cli2 reads each argument as a glob,
    /// and the prefix `:` makes it a literal path. Empty for other tools.
    pub(crate) prefix: &'static str,
    /// The check command. It must not change files. The files follow the command.
    pub(crate) check: &'static [&'static str],
    /// The fix command, or None if the tool cannot fix.
    pub(crate) fix: Option<&'static [&'static str]>,
    /// The embedded config file, if the tool has one.
    pub(crate) config: Option<Config>,
    /// Project files that the tool reads and that can weaken it. A name is a file
    /// name. `file:table.path` is a TOML table in a file, such as
    /// `pyproject.toml:tool.ruff`.
    pub(crate) others: &'static [&'static str],
    /// The dotted keys of the generated config that the exception file can set with a
    /// `rules` entry: stricter rules, or explicit Knip entrypoint and binary declarations.
    pub(crate) rule_keys: &'static [&'static str],
    /// The exception kind that adds entries to the generated config, if any.
    pub(crate) extension: Option<Extension>,
    /// How an `allow` entry turns one rule off for some files or for one package, if the tool
    /// supports it.
    pub(crate) allow: Option<AllowSupport>,
    /// A check of a project file that repoctl cannot generate, if any.
    pub(crate) project_check: Option<ProjectCheck>,
    /// A run that exits with 0 and prints to stdout is a failure. For a tool that reports
    /// findings with exit status 0 and has no flag to change it. repoctl reads only whether
    /// stdout is empty.
    pub(crate) fails_on_output: bool,
    /// Paths that must exist in the working directory before the tool runs.
    pub(crate) setup: &'static [Setup],
    /// Directories that a `Directory` tool gets as extra arguments after its command, only
    /// when they exist in the working directory, such as `src` for a `src` layout.
    pub(crate) optional_paths: &'static [&'static str],
    /// Rules that choose the arguments of `check` for each directory of a `Directory` tool, in
    /// order. The first rule that the directory matches gives the arguments, which follow
    /// `check`. When no rule matches, the tool does not run in that directory. When the list
    /// is empty, `check` runs as it is.
    pub(crate) layouts: &'static [Layout],
}

/// One rule of `Tool::layouts`.
pub(crate) struct Layout {
    pub(crate) when: Condition,
    pub(crate) args: &'static [&'static str],
}

/// A fact about the files of a directory that a layout rule tests.
pub(crate) enum Condition {
    /// A `.go` file of the module that is not a `_test.go` file has the package clause `main`.
    /// Files that the Go tool ignores do not count. See `select::layouts`.
    GoMainPackage,
    /// The module has a `_test.go` file. Files that the Go tool ignores do not count.
    GoTestFile,
}

/// A path that a step of the project creates, and that a tool needs.
pub(crate) struct Setup {
    /// A path relative to the working directory, such as "`node_modules`".
    pub(crate) path: &'static str,
    /// The step that creates the path, such as "Run the package install".
    pub(crate) hint: &'static str,
}

/// How a tool gets its files.
pub(crate) enum Scope {
    /// repoctl appends the matching files to the command, in batches.
    Files,
    /// The tool reads the Git repository and gets no file arguments. The job builder adds
    /// the arguments of each run, which depend on the mode. See `run::Scan`.
    Repository,
    /// The tool runs one time with all matching files of the repository, also with
    /// `--staged`. It finds problems only inside one run, such as clones of code.
    Whole,
    /// The tool runs one time in each marker directory, with no file arguments. The
    /// globs of the tool say which files inside a marker directory concern it.
    Directory { markers: Markers },
}

/// The directories that a `Directory` tool runs in.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Markers {
    /// The roots of Cargo projects: a `Cargo.toml` with a `[workspace]` table, or a
    /// `Cargo.toml` that has no workspace above it.
    CargoRoot,
    /// The roots of Node packages: a `package.json` that has no `package.json` in a parent
    /// directory. A workspace is one root, and its packages are not roots.
    PackageRoot,
    /// Each directory that has a file with this name, such as `tsconfig.json`.
    FileName(&'static str),
}

/// An exception kind that changes the generated config of a tool.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Extension {
    /// `words` entries become accepted words and identifiers.
    Words,
    /// `licenses` entries become allowed licenses.
    Licenses,
}

/// How the generated config of a tool turns one rule off for some files.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum AllowSupport {
    /// An entry in `overrides` of the oxlint config: `{"files": [...], "rules": {rule: "off"}}`.
    Oxlint,
    /// An argument of the deptry run of one project: `--per-rule-ignores` with the rule and
    /// the package of the entry. deptry has no config file outside `pyproject.toml`.
    Deptry,
}

/// A check of a project file for the settings of repoctl.
#[derive(Clone, Copy)]
pub(crate) enum ProjectCheck {
    /// The `[workspace.lints]` or `[lints]` table of each Cargo project.
    CargoLints,
    /// The compiler options of each `tsconfig.json` directory, from `tsc --showConfig`.
    TsConfig,
}

/// Where the executable of a tool comes from.
pub(crate) enum Source {
    /// repoctl installs the tool through mise at this exact version.
    Managed {
        /// The mise tool name, such as `ruff` or `github:owner/repo`.
        package: &'static str,
        /// The exact version.
        version: &'static str,
        /// Packages that the tool needs to install or to run, such as `node` for an `npm:`
        /// tool. repoctl installs them before the tool.
        runtime: &'static [Package],
    },
    /// The project supplies the tool, such as Clippy from its Rust toolchain.
    Project {
        /// The mise tool that the `mise.toml` of the project must pin, such as "rust".
        toolchain: &'static str,
        /// The step that fixes a missing pin.
        install_hint: &'static str,
        /// The command that prints the version, such as `cargo clippy --version`.
        version: &'static [&'static str],
        /// Packages that the commands pin by themselves, such as `deptry==0.25.1` in a `uv
        /// run`. repoctl does not install them. `repoctl tools --all` lists them, so that
        /// `task deps:update` can show the latest version.
        pinned: &'static [Package],
    },
    /// The tool runs inside repoctl.
    BuiltIn(BuiltIn),
}

/// A package that mise installs.
pub(crate) struct Package {
    pub(crate) name: &'static str,
    pub(crate) version: &'static str,
}

/// A tool that runs inside repoctl.
#[derive(Clone, Copy)]
pub(crate) enum BuiltIn {
    /// The structure limits of the `structlint` crate.
    Structlint,
}

/// The embedded config file of a tool.
pub(crate) struct Config {
    /// The file content. `include_str!` embeds it in the binary.
    pub(crate) content: &'static str,
    /// The path in the working directory where the tool finds the file, such as
    /// "ruff.toml".
    pub(crate) path: &'static str,
    /// How the tool gets the file.
    pub(crate) pass: ConfigPass,
}

impl Config {
    /// Returns true when the file is JSON, with or without comments.
    pub(crate) fn is_json(&self) -> bool {
        std::path::Path::new(self.path)
            .extension()
            .is_some_and(|extension| extension == "json" || extension == "jsonc")
    }
}

/// How a tool gets its generated config file.
pub(crate) enum ConfigPass {
    /// The flag before the path, such as "--config". It replaces `CONFIG`.
    Flag(&'static str),
    /// The environment variable that holds the directory of the file, such as
    /// "`CLIPPY_CONF_DIR`". Clippy has no config flag.
    Env(&'static str),
}
