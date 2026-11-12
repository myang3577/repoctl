//! The tool table.

mod table;

#[cfg(test)]
mod tests;

pub(crate) use table::TOOLS;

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
    /// `rules` entry. Only keys that make the tool stricter are here.
    pub(crate) rule_keys: &'static [&'static str],
}

/// Where the executable of a tool comes from.
pub(crate) enum Source {
    /// repoctl installs the tool through mise at this exact version.
    Managed {
        /// The mise tool name, such as `ruff` or `github:owner/repo`.
        package: &'static str,
        /// The exact version.
        version: &'static str,
    },
    /// The tool runs inside repoctl.
    BuiltIn(BuiltIn),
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
    /// The flag before the path, such as "--config".
    pub(crate) flag: &'static str,
}
