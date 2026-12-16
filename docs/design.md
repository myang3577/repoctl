# repoctl design

repoctl is one toolchain for all personal projects of the owner. It runs the same lint
and format checks, with the same settings, in each repository and for each language.

Agents write most of the code in these projects, and an agent fixes each failed check.
Thus the rules can be strict. The goal is clean code, not a low number of failures.

The research behind this design is in `research/`:

- [structlint rule review](research/rule-review.md): findings about the structlint
  limits in a real repository.
- [Prior art](research/prior-art.md): how other tools detect languages and install
  tools.

## Requirements

1. **One pin per project.** A project pins only the repoctl version. repoctl pins the
   version and the settings of each tool that it runs.
2. **Install only what a project needs.** A repository with no Python files does not
   download a Python tool.
3. **Detect the languages.** repoctl finds the languages from the files in the
   repository. The project does not list them.
4. **Fixed rules.** The settings are the same in each project. A project can add a
   small number of exceptions, and each exception has a reason.
5. **Native output.** Each tool prints its own output, unchanged.
6. **Two commands.** `repoctl fix` applies all formatters and automatic fixes.
   `repoctl check` reports what remains and changes no file.
7. **All languages.** A new language or tool is a new table entry. The runner logic
   does not change.
8. **Fail fast.** A missing tool, an unpinned toolchain, or a missing setup step stops
   the run with exit status 2. repoctl never skips a check that applies to a file,
   because a skipped check looks like a passed check. A file that no language covers has
   no language check. A tool skips a directory when no layout rule of the tool applies to
   it, such as deadcode in a module that has no `main` package and no test. When there is
   a choice, repoctl requires more from the project, not less.
9. **All checks.** repoctl runs formatters, linters, type checkers, structure limits,
   dependency audits, duplicate code detection, and secret scanning.

## Overview

```mermaid
flowchart TD
  A[repoctl check] --> B[git ls-files]
  B --> C[git check-attr:<br/>remove generated]
  C --> D[Match globs<br/>and markers]
  D --> E[Selected tools]
  E --> F[Check generated<br/>config files]
  F --> G[mise x tool@version<br/>-- command files]
  G --> H[Capture output]
  H --> I[Print under headers<br/>when a tool finishes]
  I --> J[Summary and<br/>exit status]
```

One run has these steps:

1. Find the repository root and list its files.
2. Remove generated and vendored files.
3. Select each tool whose globs or markers match.
4. Check that the generated config file of each selected tool is up to date.
5. Run the selected tools in parallel. mise installs a missing tool first.
6. Print the output of each tool under a header when the tool finishes. A terminal also
   shows a live list of the tools.
7. Print a summary, and exit with 0, 1, or 2.

## Components

The repository is a Cargo workspace with two crates.

| Crate                                          | Kind               | Purpose                                                           |
| ---------------------------------------------- | ------------------ | ----------------------------------------------------------------- |
| [`structlint`](../crates/structlint/README.md) | Library and binary | Structure limits for Rust, Go, Python, JavaScript, and TypeScript |
| `repoctl`                                      | Binary             | The runner. It uses structlint as a library                       |

The `repoctl` crate has these modules:

| Module       | Responsibility                                                            |
| ------------ | ------------------------------------------------------------------------- |
| `cli`        | Parses the command line                                                   |
| `files`      | Lists the files and removes generated and vendored files                  |
| `tools`      | The tool table, the language table, and the embedded config files         |
| `select`     | Matches the files to the tools                                            |
| `config`     | Checks, writes, and compares the generated config files                   |
| `lints`      | Checks the lint tables of `Cargo.toml`                                    |
| `run`        | Installs the tools, builds and runs each command, and captures its output |
| `report`     | Prints the headers, the output, the live tool list, and the summary       |
| `exceptions` | Reads and validates the project exception file                            |

## File discovery

1. repoctl runs `git rev-parse --show-toplevel` to find the repository root. All later
   commands run in the root. Outside a Git repository, repoctl stops with exit
   status 2.
2. repoctl lists the files with
   `git ls-files -z --cached --others --exclude-standard`. This gives the tracked
   files and the untracked files that Git does not ignore.
3. repoctl sends the list to `git check-attr -z --stdin linguist-generated
   linguist-vendored`. A file with either attribute set is removed. Git applies its own
   attribute rules, so repoctl has no parser for `.gitattributes`.
4. With `--staged`, repoctl uses
   `git diff --cached --name-only -z --diff-filter=ACMR` in place of step 2. This gives
   the added, copied, modified, and renamed files of the next commit.
5. With `--staged`, repoctl also runs `git diff --name-only -z`. This gives the files
   with unstaged changes. The tools read the working tree, so they would not check the
   content of the commit for these files. If a staged file is in this list, repoctl
   stops with exit status 2 and lists the files. The fix is to stage or revert the
   unstaged changes. repoctl does not stash changes.
6. With `--staged`, the tools get the staged files. The drift check, the check for other
   config files, and the `all_files` list of structlint use the full list from steps 2 and
   3, because they check the state of the repository. `fix --staged` is a usage error.

Steps 2 and 3 were tested with Git on 2026-11-12.

## Tool table

The tool table is a constant in the `tools` module. Each entry is one value of this
type:

```rust
struct Tool {
    /// The name in headers and in the exception file, such as "ruff".
    name: &'static str,
    /// Where the executable comes from.
    source: Source,
    /// Files that select the tool and that it checks, such as "**/*.py". For a
    /// `Directory` tool, the files in a marker directory that concern the tool.
    globs: &'static [&'static str],
    /// How the tool gets its files.
    scope: Scope,
    /// Text before each file argument. markdownlint-cli2 reads each argument as a
    /// glob, and the prefix `:` makes it a literal path. Empty for other tools.
    prefix: &'static str,
    /// The check command. It must not change files. It contains `CONFIG` when the
    /// tool has a config file.
    check: &'static [&'static str],
    /// The fix command, or None if the tool cannot fix.
    fix: Option<&'static [&'static str]>,
    /// The embedded config file and how the tool gets it, if the tool has one.
    config: Option<Config>,
    /// Project files that the tool reads and that can weaken it. A name is a file
    /// name. `file:table.path` is a TOML table in a file, such as
    /// `pyproject.toml:tool.ruff`.
    others: &'static [&'static str],
    /// The keys of the generated config that a `rules` entry can set. Only keys that
    /// make the tool stricter are here.
    rule_keys: &'static [&'static str],
    /// The exception kind that changes the generated config: `words` or `licenses`.
    extension: Option<Extension>,
    /// A check of a project file that repoctl cannot generate, such as `CargoLints`.
    project_check: Option<ProjectCheck>,
    /// A run that exits with 0 and prints to stdout is a failure. Only deadcode sets it.
    fails_on_output: bool,
    /// Paths that must exist in the working directory before the tool runs.
    setup: &'static [Setup],
    /// Directories that a `Directory` tool gets as extra arguments after its command, only
    /// when they exist in the working directory, such as `src` for deptry.
    optional_paths: &'static [&'static str],
    /// Rules that choose the arguments of `check` for each directory of a `Directory` tool, in
    /// order. The first rule that the directory matches gives the arguments, which follow
    /// `check`. When no rule matches, the tool does not run in that directory. When the list
    /// is empty, `check` runs as it is.
    layouts: &'static [Layout],
}

struct Layout {
    when: Condition,
    args: &'static [&'static str],
}

enum Condition {
    /// A `.go` file of the module that is not a `_test.go` file has the package clause
    /// `main`. Files that the Go tool ignores do not count.
    GoMainPackage,
    /// The module has a `_test.go` file. Files that the Go tool ignores do not count.
    GoTestFile,
}

/// The placeholder element of a command. repoctl replaces it with the config
/// arguments of the tool: the flag and the path, as two arguments.
const CONFIG: &str = "{config}";

enum Source {
    /// repoctl installs the tool through mise at this exact version.
    Managed {
        package: &'static str,
        version: &'static str,
        /// Packages that the tool needs to install or to run, such as `node` for an `npm:`
        /// tool, or `uv` for a `pipx:` tool. repoctl pins them too, and installs them
        /// before the tool.
        runtime: &'static [Package],
    },
    /// The project supplies the tool, such as Clippy from its Rust toolchain.
    Project {
        /// The mise tool that the project's mise.toml must pin, such as "rust".
        toolchain: &'static str,
        /// The step that fixes a missing pin, such as the line for `mise.toml`.
        install_hint: &'static str,
        /// The command that prints the version, such as `cargo clippy --version`.
        version: &'static [&'static str],
        /// Packages that the commands pin by themselves, such as `deptry==0.25.1` in a
        /// `uv run`. repoctl does not install them. `repoctl tools --all` lists them.
        pinned: &'static [Package],
    },
    /// The tool runs inside repoctl, such as structlint. The value says which one.
    BuiltIn(BuiltIn),
}

struct Package {
    name: &'static str,
    version: &'static str,
}

enum Scope {
    /// repoctl appends the matching files to the command, in batches.
    Files,
    /// The tool reads the Git repository and gets no file argument. The job builder makes
    /// the runs, which depend on the mode (see `Scan`). gitleaks is the only such tool.
    Repository,
    /// The tool runs one time with all its matching files, also with `--staged`. It
    /// finds problems only inside one run, such as clones of code in jscpd.
    Whole,
    /// The tool runs one time in each marker directory, with no file argument.
    Directory { markers: Markers },
}

enum Extension {
    Words,
    Licenses,
}

enum ProjectCheck {
    CargoLints,
    TsConfig,
}

enum Markers {
    /// The roots of Cargo projects: a `Cargo.toml` with a `[workspace]` table, or a
    /// `Cargo.toml` that has no `Cargo.toml` with a `[workspace]` table in a parent
    /// directory. Clippy runs once for a workspace, and not for each member.
    CargoRoot,
    /// The roots of Node packages: a `package.json` that has no `package.json` in a parent
    /// directory. A workspace is one root.
    PackageRoot,
    /// Each directory that has a file with this name, such as `tsconfig.json`.
    FileName(&'static str),
}

struct Config {
    /// The file content. `include_str!` embeds it in the binary. The file name of the
    /// embedded file is not the name in `path`, so that it is not a config file of the
    /// tool for the check of other config files.
    content: &'static str,
    /// The path in the working directory where the tool finds the file by
    /// default, such as "ruff.toml".
    path: &'static str,
    /// How the tool gets the file.
    pass: ConfigPass,
}

enum ConfigPass {
    /// The flag before the path, such as "--config". It replaces `CONFIG`.
    Flag(&'static str),
    /// The environment variable that holds the directory of the file, such as
    /// "CLIPPY_CONF_DIR". Clippy has no config flag.
    Env(&'static str),
}

struct Setup {
    /// A path relative to the working directory, such as "node_modules".
    path: &'static str,
    /// The step that creates the path, such as "Run the package install".
    hint: &'static str,
}
```

A tool with `ConfigPass::Flag` has exactly one `CONFIG` in `check` and one in `fix`. A tool
with `ConfigPass::Env` has none. A
placeholder is needed because the flag does not always go after the command. For
example, cargo-deny needs `--config` before its `check` subcommand. A unit test checks
the count.

`package` is a mise tool name, such as `ruff`, `npm:markdownlint-cli2`, or
`github:owner/repo`. The table pins one exact version for each tool. The order of the
table is the order of the output, and the order of `fix`. The config files are in
`crates/repoctl/src/tools/configs/`. The file of ruff is `ruff.repoctl.toml`, so that
repoctl itself has no file that is a `ruff.toml` in the file list.

Example entry:

```rust
Tool {
    name: "ruff",
    source: Source::Managed { package: "ruff", version: "0.17.4", runtime: &[] },
    globs: &["**/*.py", "**/*.pyi"],
    scope: Scope::Files,
    prefix: "",
    check: &["ruff", "check", "--no-fix", CONFIG],
    fix: Some(&["ruff", "check", "--fix", CONFIG]),
    config: Some(Config {
        content: include_str!("configs/ruff.repoctl.toml"),
        path: "ruff.toml",
        pass: ConfigPass::Flag("--config"),
    }),
    others: &["ruff.toml", ".ruff.toml", "pyproject.toml:tool.ruff"],
    rule_keys: &["lint.flake8-tidy-imports.banned-api"],
    extension: None,
    project_check: None,
    setup: &[],
}
```

## Language coverage

Each language must have a tool, or a reason, for each category of check. The
`tools` module has a second constant, the language table. Each entry is one value of
this type:

```rust
struct Language {
    name: &'static str,
    /// The files of the language, such as "**/*.py".
    globs: &'static [&'static str],
    /// Files that match `globs` but that are not files of the language, such as lock files.
    excludes: &'static [&'static str],
    format: Coverage,
    lint: Coverage,
    type_check: Coverage,
    dead_code: Coverage,
    unused_dependencies: Coverage,
    dependency_audit: Coverage,
    structure: Coverage,
}

enum Coverage {
    /// The names of entries in the tool table. Each category has at least one name.
    Tools(&'static [&'static str]),
    /// The category does not apply, such as type checks for Markdown.
    NotApplicable { reason: &'static str },
    /// The category applies, but repoctl has no tool for it, such as schema checks for JSON.
    NotCovered { reason: &'static str },
}
```

The type has no default value. A new language that does not set a category does not
compile. A category that does not apply, or that has no tool, must have a reason, so that a
reviewer sees the decision in the diff. `NotCovered` keeps a gap visible: `repoctl tools`
prints it as `not covered`, not as `not applicable`.

A tool entry also has `excludes`. The lock files `package-lock.json`, `npm-shrinkwrap.json`,
and `pnpm-lock.yaml` match the globs of JSON and YAML, but the package manager writes them, so
the formatter and the linters do not get them. osv-scanner still reads them.

A unit test checks each entry:

1. Each name of each `Coverage::Tools` list is an entry in the tool table, and no list is
   empty.
2. Each glob of the language is in the globs of that tool. This applies to all
   categories except `unused_dependencies` and `dependency_audit`, because those tools
   select by manifest and lock files, not by source files.

`repoctl tools` prints, for each language that has a file in the repository, the tools or
the reason of each category. A category with two tools, such as dead code for Go, prints
both names.

Tools that check all files, such as typos and gitleaks, are not part of a language.
The tool table lists them, and they run in each repository.

### Files that no language covers

A file that no language covers is skipped with no message. No language tool checks it.
Only the tools for all files, such as typos and gitleaks, check it. A build directory such
as `target/` must be in `.gitignore`.

## Selection

1. repoctl compiles the globs of each tool with the `globset` crate. structlint
   already uses this crate through `ignore`.
2. A `Files` or `Repository` tool is selected when at least one file matches its globs. Its
   file list is the matching files.
3. A `Whole` tool is selected when at least one file matches its globs. Its file list is
   all matching files of the repository. With `--staged`, the tool is selected when a
   staged file matches, and it still gets all matching files, because a partial list
   gives wrong results. osv-scanner is a `Whole` tool: with `--staged`, it is selected
   only when a staged file matches its globs, such as a lock file, and then it scans all
   lock files and `go.mod` files of the repository.
4. A `Directory` tool runs in each marker directory that has a matching file. repoctl
   finds the marker directories in the full file list. For `CargoRoot`, a `Cargo.toml` is
   a marker when it has a `[workspace]` table, or when no `Cargo.toml` in a parent
   directory has a `[workspace]` table. A matching file belongs to the deepest marker
   directory above it. With `--staged`, repoctl runs the tool in a marker directory when a
   staged file in it matches the globs. A staged list rarely has the `Cargo.toml`, but a
   changed `.rs` file must run Clippy. A tool with `layouts` runs in a marker directory
   only when a layout rule applies to it. The rules use all files of the marker
   directory, also with `--staged`, because the layout is a property of the module. A
   marker directory with no applying rule is dropped with its files, and a tool with no
   remaining directory is not selected. The rules of deadcode are in the
   [Go notes](#initial-tool-coverage).
5. The generated config files of all tools are not matched. A tool is never selected
   for its own config file, such as `ruff.toml`.
6. The exception file can remove paths from the file list of one tool. See
   [Exceptions](#exceptions).

`repoctl tools` prints the selected tools, their versions, and the files or markers
that selected each one.

## Running a tool

### Managed tools

repoctl runs a `Managed` tool with this command:

```text
mise x <runtime packages> <package>@<version> -- <command> <files>
```

repoctl replaces `CONFIG` in the command with the config flag and the config path. For
example:

```text
mise x ruff@0.17.4 -- ruff check --no-fix --config ruff.toml a.py b.py
```

Before the runs, repoctl installs the runtime packages, and then each selected `Managed`
tool with `mise install <runtime packages> <package>@<version>`, at most one for each CPU
core at the same time. The command names the runtime packages too, because a `go:` tool
finds `go` only when `go` is in the same install.
It runs the command in the system temporary directory, so that a `mise.toml` of the
project that is not trusted cannot make it fail. If an install fails, repoctl stops
with exit status 2 and prints the stderr of mise. The install is a separate step for
two reasons. `mise x` gives the same exit status 1 for a failed install and for a
failed tool. With a package name that does not exist, `mise x` prints a warning and
runs a tool of the same name from `PATH`. `mise install` fails for such a name, and
it changes no `mise.toml`.

The installed tool stays in the mise data directory, so later runs do not download it
again. A tool that is not selected never runs, so it never installs. repoctl collects
all problems of this step, prints them all, and then exits.

This was tested on 2026-11-12: `mise x ruff@0.14.0 -- ruff --version` installed
ruff 0.14.0 with no entry in any `mise.toml`, in 1.6 seconds.

repoctl needs `mise` on `PATH` when a selected tool is not built in. If it does not
start, repoctl stops with exit status 2 and prints the install command,
`curl https://mise.run | sh`, and the page
`https://mise.jdx.dev/getting-started.html`.

### Project tools

repoctl runs a `Project` tool through `mise x -- <command>`, with no tool argument.
mise then uses the `mise.toml` of the project, so the project decides the version.
For example, `mise x -- cargo clippy` uses the Rust version of the project.

The project must pin `toolchain` in its own `mise.toml`. A tool on `PATH` with no pin
is not accepted, because its version can differ on each machine. Before the run,
repoctl checks the pin in the working directory:

```text
mise ls --current --json <toolchain>
```

The pin is valid when the result has an entry whose `source.path` is a file with the name
`mise.toml` inside the repository. repoctl compares the canonical paths. A `.mise.toml`,
a `mise.local.toml`, and a `.tool-versions` file are not accepted. repoctl runs the check
one time for each toolchain and directory. If the command fails, for example for a
`mise.toml` that mise does not trust, repoctl stops with exit status 2 and prints the
stderr of mise. The result is `[]` when nothing pins the tool. A pin in the
global mise config of the user is not accepted. If the pin is not valid, repoctl stops
with exit status 2 and prints `install_hint`.

When the pin is valid and the toolchain is not installed, `mise x --` installs it
first. mise does this because its `exec_auto_install` setting is on by default.

These were tested: with `jq = "1.7"` in a `mise.toml` and jq not installed,
`mise x -- jq --version` installed jq 1.7 and ran it. `mise ls --current --json rust`
printed `[]` in a directory with no Rust pin. `mise current rust` is not usable for
this check, because it exits with status 0 when nothing pins the tool.

A toolchain can have parts that the pin must list. Clippy and rustfmt are rustup
components, so the Rust pin must list them:

```toml
[tools]
rust = { version = "1.99.1", profile = "minimal", components = "clippy,rustfmt" }
```

`mise tool rust` shows these options. After the pin check, repoctl runs the
`--version` command of each `Project` tool through `mise x --`. If it fails, repoctl
stops with exit status 2 and prints `install_hint`, such as the pin line above. The
repoctl repository uses this pin form now. It was not tested whether `mise x` adds a
component to a toolchain that is already installed.

### Setup paths

Some tools need a step of the project before they can run. For example, tsc needs
`node_modules`, and ty needs the virtual environment `.venv`. repoctl does not run
these steps, because each project owns its own setup.

Before a tool runs, repoctl checks that each `setup` path exists in the working
directory. If a path is missing, repoctl stops with exit status 2 and prints the
`hint` of that path. repoctl collects these problems with the pin problems, before it runs
the `--version` commands, because such a command can need the path.

### Built-in tools

structlint runs inside repoctl. repoctl calls
`structlint::check_files(root, files, all_files)` with the selected files and the full
file list. The function runs the per-file checks on `files`, and it runs
`directory-size` on each directory that contains a path of `files`. It counts the
entries of the directory in `all_files`, because in `--staged` mode the size of a
directory depends on all its files. The output is the same text as the `structlint`
binary, in the captured stdout of the run. A structlint error, such as a file that is
not UTF-8, is a failure of the tool with the error text in its output.

### Process details

- **Working directory:** the repository root for `Files`, `Repository`, and `Whole` tools,
  and the marker directory for `Directory` tools. A tool with `ConfigPass::Env` gets
  the variable with the working directory, such as `CLIPPY_CONF_DIR`.
- **File arguments:** paths are relative to the working directory. repoctl splits a
  long list into batches, so that each command line stays below the limit of the
  platform. repoctl uses a 256 KiB budget minus the size of the environment. Each argument
  counts as its length plus 3. The fixed part counts too: the `mise x` prefix, the command,
  and the config arguments. Each batch is one run. A `Repository` tool has no file
  arguments and has one run for each scan (see the gitleaks entry), and a `Whole` tool has
  one run with all files. A `Directory` tool has one run in each directory, with the
  arguments of its layout rule after the check command, and then the optional paths. If
  the files of a `Whole` tool do not fit in one command line,
  repoctl stops with exit status 2, because jscpd has no option to read a list of files.
  The `prefix` of a tool counts in the size of each file argument.
- **Parallel runs:** `check` runs the selected tools at the same time, in one pool of
  at most one thread for each CPU core. Each run gets its own pipes for stdout and
  stderr, and repoctl reads both without a deadlock.
- **Exit status of a tool:** 0 is a pass. Any other status, or a stop by a signal, is a
  failure. A program that cannot start stops repoctl with exit status 2.
- **Color:** the output goes to a pipe, not a terminal. Most tools then print no
  color codes, and agents get plain text.
- **Environment:** each tool inherits the environment of repoctl.

## Settings

repoctl owns the settings of each tool. A project cannot weaken them.

1. **Generated config files.** The directory `src/tools/configs/` of the crate has one file for
   each tool that has a config file. `include_str!` embeds each file in the binary.
   repoctl adds the entries of the exception file, and writes the result to `path` in
   the working directory of the tool: the root, or each marker directory of a `Directory`
   tool. The first line says that repoctl generates the file, when the file format has
   comments. A JSON file without comments, such as `.jscpd.json`, has no such line.
2. **The files are committed.** Each repository commits its generated files. Then
   editors, agents, and direct tool runs, such as `ruff check`, use the same settings
   as `repoctl check`. This is also true in a new clone and in CI.
3. **Drift check.** `repoctl fix` writes the generated files. `repoctl check` compares
   each file with the content that repoctl would write. A missing or different file
   is a failure, with exit status 1, under the header `== repoctl`, with one line for
   each file and the fix `run repoctl fix`. The tools still run. A manual edit to a
   generated file therefore fails the check. A change of line endings only is not
   drift, because a Git checkout on Windows can change them. The root `.gitattributes`
   sets `eol=lf` for the embedded files, and repoctl also writes and compares the
   embedded content with LF. The `others` of a tool can name a table or a key in a JSON
   file, such as `package.json:jscpd`. A generated file of a tool that no selection uses,
   such as `biome.json` after the last JSON file is removed, is also a failure. repoctl
   knows such a file by its first line, or by content equal to the embedded file for a
   JSON file without comments. A file at the same path that the project wrote stays.
   `repoctl fix` first removes these files and
   writes the generated files, then runs the fix commands one at a time, then runs
   the formatters again, then runs
   `check` and uses its exit status. A tool with no fix command runs nothing in `fix`.
4. **Explicit config path.** repoctl still passes the path with the flag of the tool,
   such as `ruff --config ruff.toml`. Then a config file in a subdirectory cannot
   replace the settings in a repoctl run. This was tested with ruff 0.14.0: with
   `--config <path>`, ruff ignored a root `ruff.toml` and a nested `ruff.toml`.
5. **Other config files fail the check.** A file in `others` of a selected tool at any
   place in the file list fails the check with exit status 1, under the header
   `== repoctl`, except the generated file of the same tool. The tools still run. A
   file that cannot be read, or that is not valid TOML when `others` names a table, is
   also a failure. For example, a `ruff.toml` in a subdirectory or a `[tool.ruff]` table in a
   `pyproject.toml` is a failure. Without this rule, an editor would use the nested
   file, and its results would differ from `repoctl check`.
6. **Project files that repoctl cannot generate.** Some tools read a file that the
   project owns. repoctl then checks the file, and fails when the file is less strict
   than the settings of repoctl:
   - **tsc:** repoctl runs `tsc --showConfig` in each directory with a
     `tsconfig.json`. The embedded file `configs/tsconfig.repoctl.json` holds the required
     compiler options, such as `"strict": true`. `tsc` does not expand `strict`, so
     repoctl compares the key itself. A missing option or an option with a different value
     is a failure under the header `== repoctl`, with exit status 1, and the tools still
     run. This also finds an option that a child config turns off.
   - **Rust lints:** Clippy reads lint levels from the `[workspace.lints]` or `[lints]`
     table of `Cargo.toml`. The embedded file `lints/cargo-lints.toml` has the lint
     levels of repoctl. For each Cargo root where Clippy runs, repoctl checks that a
     workspace root has each lint in `[workspace.lints]` at the same or a higher level
     (`allow`, `warn`, `deny`, `forbid`), with the same `priority` for a group such as
     `pedantic`. A package that is not in a workspace needs the lints in its own
     `[lints]` table. repoctl also checks that each workspace member has `[lints]
     workspace = true`. It gets the members from `cargo metadata --no-deps`, so that
     `members` and `exclude` apply as in Cargo. The lint levels are not passed as flags,
     so rust-analyzer and a direct `cargo clippy` use the same levels. An
     `#[expect(..., reason = "...")]` attribute in the code still applies to one item.
     The table of tft-ai has three more lints that repoctl leaves out: `float_cmp` is
     already denied through `pedantic`, and `disallowed_methods` and `disallowed_types`
     are denied through `all` and do nothing without a list. The Clippy `rules` entries
     add such lists for a project.

   A new tool that reads a project file needs one of these two methods: a generated
   file, or a check of the project file.

7. **Flags.** A tool without a config file gets its settings as flags in the `check`
   and `fix` commands of its entry. An editor does not see these flags, so a tool
   with a config file is preferred.

### Notes on tool settings

- **rustfmt:** the generated `rustfmt.toml` sets `edition = "2024"` and
  `style_edition = "2024"` for each project, because rustfmt reads a file that it gets
  directly as edition 2015. A project on an older edition gets the 2024 parse and style.
- **ruff:** with a config file in a parent directory, ruff does not read the
  `pyproject.toml` of a project. It then uses its default Python version, and it sorts the
  packages of the project as third-party imports. For tft-ai, with `requires-python =
  ">=3.15"` in `python/`, this gave 230 false findings of TC004 and F821 and 86 of I001. Thus
  the generated `ruff.toml` gets `src` and the Python version from each `pyproject.toml` in
  the file list:
  - `src`: the directory of the file and its `src` directory. For a root project this is
    `[".", "src"]`, the default of ruff.
  - The version: the lowest `major.minor` of the specifiers of `requires-python` that give
    a lower bound (`==`, `===`, `~=`, `>`, and `>=`), when ruff knows it as a
    `target-version`. This is the rule of ruff. `<3.13` and `>=3` give no version.
  - One version for all projects is `target-version`. With different versions, the version
    of the root project is `target-version`, and each other project gets an entry of
    `per-file-target-version` for `<directory>/**`. A project with the version that its
    files already have gets no entry. ruff 0.17.4 has no order for two globs of
    `per-file-target-version` that match one file, so a project with an entry cannot contain
    a project with a different version: repoctl stops with exit status 2.
  - With no `pyproject.toml`, the file is the embedded content.
- **typos:** both check and fix pass `--force-exclude`. Without it, explicit file paths
  bypass the tool's binary exclusions, and `--write-changes` can corrupt binary assets.
  repoctl passes `--isolated` with `--config`. Without it, typos still reads a
  `_typos.toml` of a parent or a subdirectory. The base config accepts `CPY` and `CPY001`, because the
  generated ruff config of a Python repository ignores the ruff rule `CPY001`.
- **cargo-deny:** repoctl runs `check advisories licenses bans sources`, and the generated
  `deny.toml` sets `yanked = "deny"`. cargo-deny is the dependency audit of Rust, because
  osv-scanner does not report yanked crates, and cargo-deny cannot turn off its
  vulnerability reports. osv-scanner does not read `Cargo.lock`, so that each advisory is
  reported one time. The advisory check downloads the RustSec database, so it needs the
  network.
- **markdownlint-cli2:** the tool cannot stop its search for config files. With a
  literal path argument, a config file in a subdirectory and a config file above the
  repository did not change the result in the tests of 2026-11-12. The check for other
  config files still reports the files in the repository. MD025 and MD041 recognize
  only a column-zero YAML `title` key as the document title; nested keys must not
  suppress a missing heading or cause a false duplicate-title diagnostic.
- **oxlint:** the universal baseline supports Node and browser source. It disables
  `import/no-nodejs-modules`, which is a browser-only policy, but keeps
  `unicorn/prefer-node-protocol`. Runtime-specific import boundaries belong to the
  project. `vitest/no-hooks` conflicts with hook-based setup and cleanup, so it is
  disabled. `vitest/require-hook` is enabled only for `.test` and `.spec` files across
  all eight supported extensions. TypeScript and JSX filenames accept PascalCase
  or kebab-case for modules, components, and routes. Other JavaScript filenames
  retain kebab-case enforcement. Mixed separators still fail.
- **vulture:** `@pytest.fixture` dynamically registers a function with pytest. The
  baseline ignores only that decorator when deciding whether a function is unused.
  It still reports unused local variables in fixture bodies and unused ordinary
  functions; confidence stays at 60 and test files remain in the inventory.
- **oxfmt:** it also formats JSON, YAML, TOML, and HTML. An override sets
  `trailingComma` to `none` for `.jsonc` files: oxfmt adds a trailing comma there by default,
  and some JSONC readers, such as the parser of repoctl for its embedded configs, reject it.
  `.prettierignore` can exclude files, so it is in `others`. oxfmt also reads
  `.editorconfig`, such as `end_of_line`, with an explicit config path. repoctl does not
  check this file.
- **biome:** Biome formats and lints CSS, and it lints JSON. oxfmt formats JSON, and oxfmt
  and oxlint own the other languages, so Biome does not format the same files a second time.
  The generated `biome.json` limits `files.includes` to `**/*.css`, `**/*.json`, and
  `**/*.jsonc`, turns off the JSON formatter, and turns off the formatter and the linter of
  JavaScript, HTML, GraphQL, and Grit. The JSON linter finds duplicate keys, and a comment in
  a `.json` file that Biome does not know as JSONC is a parse error. One Biome command
  formats and lints CSS, so CSS needs no second tool. `css.parser.tailwindDirectives`
  is on, so Tailwind `@theme`, `@apply`, and `@utility` parse. Plain CSS is not affected.
  The check is `biome check --error-on-warnings`, so each diagnostic fails. The fix is
  `biome check --write`, which applies safe fixes only. repoctl never passes `--unsafe`.
  Biome rejects a `//` comment in `biome.json` (tested with 2.5.15), so the file has no
  generated-file header, like `.jscpd.json`. `repoctl check` still compares the
  file with the generated content. `biome.json` and `biome.jsonc` are in `others`, so a
  nested file fails the check. The exception file has no `rules` keys for biome.
- **yamllint:** oxfmt owns the layout of YAML, so the rules that check only the layout are off:
  `braces`, `brackets`, `colons`, `commas`, `empty-lines`, `hyphens`, `indentation`,
  `new-line-at-end-of-file`, `new-lines`, and `trailing-spaces`. Some of them contradict
  oxfmt: `braces` rejects the space that oxfmt puts inside `{ }`. The other rules of the
  `default` preset stay on, with `line-length` at 100, the `printWidth` of oxfmt. `truthy`
  does not check keys, because a GitHub Actions workflow has the key `on`. `octal-values` and
  `float-values` are on with all their options. `--strict` makes each warning fail.
- **actionlint:** it runs ShellCheck on the `run` scripts, and repoctl installs ShellCheck
  as a runtime package. `-pyflakes=` turns off pyflakes, so the result does not depend on the
  tools on `PATH`. actionlint reads `.github/actionlint.yaml`, which can ignore errors, so
  `actionlint.yaml` and `actionlint.yml` are in `others`.
- **zizmor:** the `pedantic` persona reports code smells too, but not the likely false
  positives of `auditor`. `--config` loads only the generated `zizmor.yml`, and
  `--no-ignores` turns off the `# zizmor: ignore` comments and the ignore rules of a config. The
  generated config turns off one audit, `self-repository`: it asks for `uses: $/...` in a call
  of a workflow of the same repository, and actionlint 1.7.12 rejects that call as invalid. The
  two rules contradict, and the `./...` form is the one that both GitHub and actionlint accept.
  `--offline` gives the same result with and without a GitHub token. Without it and without a
  token, zizmor runs offline and prints a warning on each run. The audits that need the GitHub
  API, such as `known-vulnerable-actions`, thus do not run, and the dependency audit of GitHub
  Actions is not covered. `--quiet` and
  `--format=github` print nothing when there is no finding; the plain format prints a line.
- **tombi:** it checks each TOML file against the schema that it finds by the file name. The
  schemas of `Cargo.toml` and `pyproject.toml` are built in. For other files it downloads the
  SchemaStore catalog and caches it for 24 hours. `--error-on-warnings` also fails a run when
  a schema cannot be downloaded. `--quiet` removes the summary line that tombi prints when
  all files pass. tombi does not format: oxfmt formats TOML. `tombi.toml`, `.tombi.toml`, and
  `pyproject.toml:tool.tombi` are in `others`.
- **html-validate:** the generated `.htmlvalidate.json` sets `root` and extends the
  `recommended` and `prettier` presets. The `prettier` preset turns off the rules that
  contradict the output of a Prettier-compatible formatter, such as `void-style`.
  `--max-warnings=0` makes each warning fail.
- **gitleaks:** repoctl uses `gitleaks git`, the mode that gitleaks recommends for hooks
  and CI, and not `gitleaks dir`. `gitleaks dir` scans the whole directory when it gets two
  or more paths (gitleaks issue #1888), so it needs one run for each file, and each run
  loads the rules again (about 0.27 s of CPU). It also does not respect `.gitignore`
  (issues #1195 and #2060). `Repository` scope: each scan is a separate job, with the
  shared flags of the `check` command and the generated config. `--pre-commit` scans
  `git diff`, which is the unstaged changes, and `--pre-commit --staged` scans the staged
  changes. `repoctl check --staged` runs one scan: `gitleaks git --pre-commit --staged`.
  `repoctl check` runs up to three scans:
  1. `--pre-commit --staged`: the staged changes.
  2. `--pre-commit`: the unstaged changes.
  3. `--log-opts="<base>..HEAD"`: the commits of `HEAD` that are not on the remote default
     branch. `<default>` is the ref that `refs/remotes/origin/HEAD` points to, and
     `<base>` is `git merge-base HEAD <default>`. When `HEAD` is the base, there is no
     scan of commits. Without a remote default branch (no `origin`, or no
     `origin/HEAD`), the scan has no `--log-opts` and covers all commits of `HEAD`.

  Untracked files are not scanned. The hook scans them when they are staged. repoctl does
  not scan the history of the default branch: that is a one-time scan in the onboarding.
  repoctl does not use `gitleaks protect` or `gitleaks detect`: they are deprecated since
  gitleaks 8.19.0 and hidden in 8.30.1.

- **jscpd:** the threshold is 0, so each clone fails. jscpd skips a file that has fewer
  tokens than `minTokens`.

### Exception policy

A shared exception is a rule that is off, a rule option, or an allow-list entry in the shared
base config. repoctl accepts a shared exception only in these cases:

1. Two enabled rules contradict each other, or one rule duplicates another.
2. A platform or library type or API cannot be changed.

Each exception needs a probe test or a documented probe: a small input that the rule flags
before the exception and accepts after it. "The fix is large" is never a reason.

An exception for one library goes into a library profile (below), never into the shared base.

### Library profiles

A library profile adds oxlint config entries only when a project depends on an npm package.
The package name must be a key in `dependencies`, `devDependencies`, `peerDependencies`, or
`optionalDependencies` of a `package.json` in the file list of repoctl (the tracked files, as in
File discovery). A `package.json` that cannot be parsed adds no name.

The profiles are data, in `crates/repoctl/src/tools/configs/oxlint.profiles.json`. Each entry
has a `package`, a `reason`, and a `rules` object, like the `rules` object of the oxlint config.
A new profile needs no code. repoctl applies the profiles of the dependencies in the order of
the file, and merges each rule setting into the embedded base:

- The severity of the profile replaces the severity of the base.
- A list in the options is appended to the list of the same name, such as the `allow` list of
  `typescript/prefer-readonly-parameter-types` and the `exceptions` list of `eslint/id-length`.
- Any other option is replaced.
- A rule that the base does not have is added at the start of `rules`.
- The `overrides` of a profile (optional, entries of `files` and `rules` as in the oxlint config)
  go after the `overrides` of the base, so they win for the files that they name. An override
  holds the full setting of its rules, because it replaces the options.

The comments of the base stay. The generated `.oxlintrc.json` depends on the dependency set of
the project, in the same way as the generated `knip.jsonc` depends on the file list. Thus
`repoctl check` reports drift after a dependency change, and `repoctl fix` writes the file again.
The `repoctl.toml` `rules` entries apply after the profiles.

| Package                                           | Entry                                                                                                                                                                                                                                                                               | Reason                                                                                                                                                                               |
| ------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `aws-cdk-lib`                                     | readonly allow-list: `Bucket`, `Duration`, `HttpApi`, `IFunction`, `IMetric`, `IStateMachine`, `StackProps`, `StateMachine`, `Topic`                                                                                                                                                | CDK types are mutable by design                                                                                                                                                      |
| `constructs`                                      | readonly allow-list: `Construct`                                                                                                                                                                                                                                                    | The CDK base type is mutable by design                                                                                                                                               |
| `typescript`, `typescript-api`                    | readonly allow-list: ten compiler API node types, one entry for each package name                                                                                                                                                                                                   | The compiler owns the nodes. `typescript-api` is the TypeScript 6 alias                                                                                                              |
| `@tanstack/react-router`, `@tanstack/router-core` | `typescript/only-throw-error` allows `Redirect`                                                                                                                                                                                                                                     | Router loaders must `throw redirect(...)`                                                                                                                                            |
| `framer-motion`, `motion`                         | `eslint/id-length` exception `m`                                                                                                                                                                                                                                                    | The libraries export the component `m`                                                                                                                                               |
| `three`                                           | readonly allow-list: `AnimationAction`                                                                                                                                                                                                                                              | three.js animation actions change state through their API                                                                                                                            |
| `next`                                            | App Router special files: `import/no-default-export` off; `page`/`layout`: `react/only-export-components` accepts segment config and metadata names; `page`/`layout`/`route`, `proxy`, `middleware`: `import/group-exports` off; readonly allow-list: `NextRequest`, `NextResponse` | Next.js requires default exports, and requires `export const` for segment config (see below)                                                                                         |
| `server-only`, `client-only`                      | `import/no-unassigned-import` allows the bare import                                                                                                                                                                                                                                | The import exists only for its side effect                                                                                                                                           |
| `drizzle-orm`                                     | `unicorn/no-null` off; readonly allow-list: `ExtraConfigColumn`, `PgColumn`, `PgDatabase`, `PgTransaction`, `PostgresJsDatabase`, `SQL`, `SQLWrapper`; `unicorn/no-thenable` off in `*.test.*` and `*.spec.*`                                                                       | SQL NULL is `null` in row types (owner decision). Database, transaction, and SQL types are mutable by design. Query builders are thenable, so test doubles define `then`             |
| `motion`                                          | also readonly allow-list: `PanInfo` (declared in `motion-dom`) and the React `PointerEvent`                                                                                                                                                                                         | motion owns the drag event type, and `dragControls.start` takes the React `PointerEvent`                                                                                             |
| `@react-three/fiber`                              | `react/no-unknown-property` option `ignore`: `intensity`, `position`, `object`                                                                                                                                                                                                      | React Three Fiber element props are props of three.js objects, not DOM props                                                                                                         |
| `wxt`                                             | `import/no-default-export` off in entrypoint `.ts` and `.js` files (`entrypoints/<name>.ts`, `entrypoints/<name>/index.ts`, in the root or in `src`); readonly allow-list: `ContentScriptContext`                                                                                   | WXT requires `export default defineBackground(...)`, `defineContentScript(...)`, or `defineUnlistedScript(...)` in each entrypoint file. WXT owns the mutable content script context |

The probe for `three` and `@react-three/fiber`: a parameter of type `AnimationAction` fails the
readonly rule without the entry, and `<pointLight intensity={1} position={[0, 1, 2]} />` fails
`react/no-unknown-property` without the option (oxlint 1.93.0).

Probes for the Next.js, Drizzle, and React profiles (oxlint 1.93.0, Next.js 16.4.2, drizzle-orm
0.45.4):

- `const dynamic = "force-dynamic"; export { dynamic };` fails `next build` ("mustn't be
  reexported"). The same holds for `dynamicParams`, `revalidate`, `fetchCache`, `runtime`, and
  `preferredRegion`. For `maxDuration` the build passes but ignores the value: the function
  manifest has no entry. Segment config must be `export const`, and one `export const` plus
  `export function GET` is two export declarations. `one-var` is `never`, so one declaration with
  several declarators is not allowed. `import/exports-last` has no conflict: the exports can go
  at the end of the file.
- `PostgresJsDatabase<typeof schema>`, `PgTransaction`, and `SQL` parameters fail the rule
  without the allow-list. The callback `(table) => [...]` of `pgTable` has an inferred parameter
  of mapped `ExtraConfigColumn` properties.
  A local `type AppDb = PostgresJsDatabase<typeof schema>` alias is matched by its own name, so
  a parameter of type `AppDb` still fails. Write `PostgresJsDatabase<typeof schema>` in the
  parameter, or add a project exception.
- `typeof db` from `drizzle(postgres(url))` needs only the `drizzle-orm` entries. The `postgres` `Sql`
  client type needs no entry.
- `{ then: ... }` in a test double fails `unicorn/no-thenable`.

Probes for the WXT profile (oxlint 1.93.0, WXT 0.21.4):

- WXT finds an entrypoint as `<entrypointsDir>/<name>.<ext>` or `<entrypointsDir>/<name>/index.<ext>`,
  with `ext` from `[jt]s?(x)`. `entrypointsDir` is `entrypoints` in `srcDir`, which is the project
  root or `src`. The profile uses the same two shapes for `.ts` and `.js`. A file in a deeper
  directory, or outside `entrypoints`, still fails `import/no-default-export`.
- `*.config.ts` (`wxt.config.ts`) needs no entry: the base already turns the rule off for tool
  config files.
- `ContentScriptContext` fails the readonly rule as a parameter. `Readonly<ContentScriptContext>`
  still fails the rule, and `createShadowRootUi(ctx, ...)` rejects `Readonly<...>` and a
  `Pick<ContentScriptContext, ...>` subset (TS2739, TS2740), because the class has private members.
  The allow entry matches the package `wxt`.
- A `.tsx` content script with `export default defineContentScript(...)` fails
  `react/only-export-components` ("Fast refresh can't handle anonymous components"), and no option
  fixes it. There is a valid rewrite, so there is no exception: keep the entrypoint as `.ts`, and
  put the React code in a `.tsx` file outside `entrypoints` that the entrypoint imports. The
  profile therefore covers `.ts` and `.js` entrypoints only.

Items that look like conflicts but have a valid rewrite, so they have no exception:

- `eslint/new-cap` for `next/font/google`: `import { Manrope as manrope } from "next/font/google"`
  passes the Next.js font transform (checked with `next build`) and the rule.
- `eslint/new-cap` for the better-auth handler: `const { GET: handle } = toNextJsHandler(auth);`.
- `unicorn/no-null` in React components: `return undefined` renders nothing in React 19 and
  passes type check and lint.
- `unicorn/max-nested-calls` for `and(eq(...), or(...))`: use named constants.
- React event types (`ChangeEvent`, `FocusEvent`, `KeyboardEvent`, `MouseEvent`, `PointerEvent`,
  `SyntheticEvent`): the full type fails the readonly rule, also as `Readonly<...>`, but a `Pick<...>`
  subset of the fields that the handler reads passes, for example
  `Pick<KeyboardEvent<HTMLInputElement>, "key" | "shiftKey">`. There is no `react` profile. The
  exception is an event that goes to a library call, such as `dragControls.start(event)`: a `Pick`
  subset does not type check there, so the `motion` profile allows `PointerEvent`.
- Readonly: `Readonly<RefObject<HTMLElement | null>>` passes, so `RefObject` has no entry.
  `FormEvent`, `ComponentProps`, and `ComponentPropsWithoutRef` had no finding that an allow
  entry fixes.
- `import/exports-last` in Next.js files: move the exports to the end of the file.

### Readonly framework inputs

`typescript/prefer-readonly-parameter-types` remains at error level. Its shared allowlist
contains thirteen TypeScript DOM/canvas/fetch/byte declarations and five React declarations
(`Element`, `ForwardedRef`, `ReactElement`, `ReactNode`, and `ReactPortal`). A `forwardRef`
component must take a `ref` parameter of the type `ForwardedRef`. Library types, such as
AWS CDK and the TypeScript compiler API, are in library profiles.
The exact names are in `crates/repoctl/src/tools/configs/oxlint.repoctl.jsonc` and
`oxlint.profiles.json`.
The entries match TypeScript library types or the `react` package, so local types with
the same names do not get an unrestricted name exception.

DOM handles support imperative writes and APIs such as `ResizeObserver.observe` require
real elements. React render values pass through consumers without exposing application
ownership of their internals. These framework types have this explicit exception;
application DTOs, arrays, maps, sets, refs, events, CSS properties, and other types retain
their checks. Constructor properties and inferred parameters remain checked, and mutable
methods keep their existing treatment. Project exceptions cannot replace this rule.

### Type-only imports

`import/consistent-type-specifier-style` requires a separate `import type` statement,
and `eslint/no-duplicate-imports` rejects a second import from one module. The shared
config sets `allowSeparateTypeImports` so that one value import and one type-only import
from the same module can exist together. Both rules stay at error level. Duplicate value
imports, duplicate type-only imports, and inline `type` specifiers still fail.

### Promise and naming rule conflicts

`typescript/no-floating-promises` requires a mark on each promise that is not awaited.
`promise/prefer-await-to-then` rejects `.catch`, and a synchronous event handler cannot await.
`eslint/no-void` therefore sets `allowAsStatement`: `void promise;` is the only accepted mark.
`void` in an expression still fails. `eslint/id-length` accepts `x` and `y` because chart and
coordinate APIs use them as keys. The name `m` is in the `framer-motion` and `motion` profiles.
`import/no-unassigned-import` allows modules named `register` and stylesheets, which exist
only for their side effect.
`typescript/only-throw-error` allows the `Redirect` type in the TanStack Router profiles.

`eslint/one-var` is `never`: one declaration for each statement. `react/preserve-manual-memoization`
flags a `useMemo` that depends on a `useCallback` of the same multi-declarator `const`, and
`one-var` with its default `always` requires that form. Probe (oxlint 1.93.0):
`const a = useCallback(..., []), b = useMemo(..., [a]);` fails `preserve-manual-memoization`.
The split form passes with `never` and fails the default `one-var`. `eslint/sort-vars`
stays on, but it checks only a declaration that has several declarators, so with `never` it
has nothing to report. It still applies if a project config turns `one-var` off.

`vitest/prefer-describe-function-title` requires `describe(fn)` for a suite about an imported
function, and `vitest/valid-title` rejects a title that is not a string. `valid-title` sets
`allowArguments`, so both rules stay on. String titles keep all `valid-title` checks.

`vitest/prefer-called-once` and `vitest/prefer-called-times` reject each other's form for one
call. Both stay on: tests use `toHaveBeenCalledExactlyOnceWith(...)`, which also checks the
call arguments.

Two rule pairs contradict each other, so one rule of each pair is off:

- `vitest/prefer-to-be-truthy` and `vitest/prefer-to-be-falsy` reject `toBe(true)`, and
  `vitest/prefer-strict-boolean-matchers` rejects `toBeTruthy()`. The strict matcher stays,
  because `toBe(true)` fails for a truthy value that is not a boolean.
- The base `eslint/require-await` rejects an async function that returns a promise without
  `await`, and `typescript/promise-function-async` requires that function to be async.
  `typescript/require-await` replaces the base rule: it accepts a returned promise and still
  rejects an async function that returns a plain value.

Function length has one owner: structlint, with 100 code lines for each outermost function in
every language. `eslint/max-lines-per-function` duplicates it with a second limit of 50 lines
that counts blank lines and comments, so it is off. Probe (oxlint 1.93.0): a function with 62
statements fails the rule and passes structlint.

### Rewrites that satisfy all rules

These conflicts looked real, but a probe (oxlint 1.93.0, `@types/node`) found valid code, so
they have no exception. See "Valid rewrites" in [development](development.md).

- A delayed promise call: `setTimeout(() => { void work(); }, delay)`.
- `forwardRef`: a named function declaration, then `forwardRef(render)`.
- A unit string: `Number(text.replace(/px$/v, ""))`.
- A callback-only API: `Promise.withResolvers()` and `once()` from `node:events`.
- A sequential await: recursion, or an async generator that uses `yield*`.

### Automatic-fix safety

Oxlint 1.93.0 classifies several behavior-changing or type-breaking fixes as ordinary
fixes, not suggestions or dangerous fixes. The fix command omits six rules through CLI
`--allow` arguments: `vitest/consistent-test-it`, `vitest/prefer-called-with`,
`vitest/prefer-strict-boolean-matchers`, `vitest/prefer-mock-return-shorthand`,
`unicorn/prefer-dom-node-dataset`, and `unicorn/no-useless-undefined`.
These arguments are not used by the check command. The generated lint configuration
is unchanged, and the final check still reports every rule. Other fixes still need review.

The last three fixes can snapshot a dynamic mock and reuse its result, replace an
`Element.getAttribute` read with an invalid `dataset` access that changes missing-value
semantics, or remove a required argument whose type includes `undefined`. A numeric
conversion of a missing attribute must not change from zero to `NaN`.
Regression tests preserve imports, matcher meaning, dynamic reads, fresh mock results,
and required arguments. They compile authored TypeScript, execute all five Vitest cases
before and after fixing, and verify repeated fixes leave both source files unchanged.

Fixers remain sequential. After the initial fix pass, repoctl reruns tools assigned to
formatting in the language table, in their original table order. This final formatting
pass handles edits made by linters, dead-code tools, or spelling fixes after formatting.
The final check still uses the normal parallel runner and native diagnostics. A failing
check is not hidden by a successful fixer.

## Exceptions

The exception file holds the settings that must differ between projects. The
name is `repoctl.toml`, in the repository root.

The file has a fixed schema. repoctl parses it with the `toml` crate into a `toml::Table`
and converts the table to typed entries by hand. It does not use `serde` derive, because
derive adds a crate with a license that the project does not allow. It rejects each
unknown key, at the top level and in each entry. Each entry must have a `reason` that is
not empty. A missing key, a wrong type, or a blank reason stops repoctl with exit
status 2. The message has the file, the entry, and the problem.

| Entry kind | Effect                                 | Example from tft-ai                                             |
| ---------- | -------------------------------------- | --------------------------------------------------------------- |
| `words`    | Words that typos accepts               | A game name, and source IDs that have a spelling error          |
| `skip`     | Paths that one tool does not get       | `data/snapshots/` for typos, because it is raw third-party data |
| `licenses` | Extra licenses that cargo-deny accepts | `Unicode-3.0` for `unicode-ident`                               |
| `rules`    | Stricter rules for one tool            | Clippy `disallowed-types` for `HashMap`, for replay             |
| `allow`    | One rule off for listed paths          | `eslint/no-console` for the one log sink file, for oxlint       |
| `allow`    | One rule off for one package           | `DEP002` for `tensorboard`, which `torch` imports, for deptry   |

```toml
[[words]]
word = "Zhonya"
reason = "Item name"

[[skip]]
tool = "typos"
path = "data/snapshots/"
reason = "Raw third-party data must stay unchanged"

[[allow]]
tool = "oxlint"
rule = "eslint/no-console"
path = "src/server/observability/server-logger.ts"
reason = "The log sink. Vercel reads the log level from the console method."
```

Rules for each kind:

- **`words`:** repoctl adds the word to `default.extend-words` and to
  `default.extend-identifiers` of the generated `typos.toml`. The same word two times is
  an error.
- **`licenses`:** repoctl adds the SPDX id to `licenses.allow` of the generated
  `deny.toml`. A license that the base list has, and the same license two times, is an
  error with exit status 2.

- **`skip`:** the path is relative to the root. A trailing `/` means a directory. The
  path is removed from the file list of that tool only. An unknown tool, or a path that
  matches no file of the repository, stops repoctl with exit status 2, because a stale
  exception must be removed. A `Directory` tool has no file list, so a `skip` for it also
  stops repoctl with exit status 2.
- **`rules`:** each tool has a list of allowed keys in its table entry (`rule_keys`). The
  list has keys that make the tool stricter, plus explicit Knip declarations, known
  Git source declarations, named duplicate crate versions (`bans.skip`), and named advisories
  (`advisories.ignore`) below. repoctl adds the value at the dotted
  key to the generated config, then the drift check compares the result. A key that is
  not in the list, or that the embedded config of repoctl already has, stops repoctl
  with exit status 2. Several entries for the same key are merged in file order: arrays
  are joined, tables are joined, and any other value or any inner key can be set only one
  time. Entries for the same key with different types are an error. The generated file
  keeps the embedded content and its comments. repoctl adds a top-level key, such as the
  Clippy key `disallowed-types`, before the first table. New keys of existing tables go
  below their header; other tables go at the end. Original keys cannot be replaced.
  The Clippy keys are `disallowed-types`, `disallowed-methods`, and
  `disallowed-macros`.
- **`allow`:** one rule is off for the listed paths, in the generated config of one tool. It
  is for a file where a rule fires on correct code by design, such as the one log sink that
  must call `console`. It is narrower than `skip`, which removes the whole file from the
  tool, and than `rules`, which can only make a tool stricter. A suppression comment in the
  source stays forbidden. The keys are `tool`, `rule`, `path`, and `reason`, all strings.
  `path` follows `skip`: relative to the root, a trailing `/` means a directory, and a
  directory without `/` gets the same hint. A tool supports `allow` only when its table
  entry has an `allow` field that says how to turn one rule off for some files. Today that is
  oxlint only: an entry of `overrides` with `files` (the path, or `path/**` for a directory)
  and `rules` with the rule set to `"off"`. repoctl adds it after the embedded overrides and
  after the `rules` overrides, so it wins, and the drift check covers it. Entries for the
  same rule are one override with the files in file order. Any other tool stops repoctl with
  exit status 2, and the message names the tools that support `allow`. These cases also
  stop repoctl with exit status 2: an unknown tool, a path that matches no file, the same
  tool, rule, and path two times, and a rule that the generated config does not turn on.
  For oxlint, a rule is on when its entry in `rules` is not `off`. A rule with no entry is
  on when its plugin is in `plugins` and a category other than `restriction` is `error`; repoctl has
  no list of the category of each rule, so this check is not exact.
- **`allow` for deptry:** one rule is off for one package of one project. It is for a
  package that deptry cannot see, such as a dependency that another package imports at run
  time. The entry has one more key, `package`. `path` is the `pyproject.toml` of the project,
  and `rule` is one of `DEP001` to `DEP005`. deptry reads settings only from the
  `[tool.deptry]` table of the `pyproject.toml`, which repoctl forbids, so the entry is an
  argument of the deptry run in the directory of that file: `--per-rule-ignores` with a
  mapping such as `DEP002=tensorboard|numpy,DEP001=yaml`. Thus `package` is one name with no
  `,`, `|`, `=`, or space. These cases stop repoctl with exit status 2: a rule that is not a
  deptry rule, a `path` that is not a `pyproject.toml` in the file list, no `package`, the
  same entry two times, and `package` in an entry of another tool. repoctl does not check
  that the project declares or imports the package.
- **JSON configs:** the embedded config of oxlint is JSON with whole-line `//` comments. The
  keys are `<object>.<name>`, such as `rules.eslint/no-restricted-imports`. repoctl adds each
  entry as a line after the line of the object, so the comments stay, and it compares the
  parsed result with the expected JSON. A key can be set one time, because an oxlint rule
  value, such as `["error", {...}]`, is not merged. An entry with `files` is an entry of
  `overrides` instead, so the same key can have several entries with different `files`. The
  oxlint keys are
  `rules.eslint/no-restricted-imports`, `rules.eslint/no-restricted-globals`, and
  `rules.typescript/no-restricted-types`.
- **Knip:** `entry` adds exact discovered JavaScript or TypeScript paths relative to the
  repository root, with a discovered owning `package.json`. They are assigned to the
  deepest discovered package and supplement
  the default root and `src` entry patterns. Plugins remain enabled. `ignoreBinaries`
  names commands managed outside npm, such as a mise-pinned Task executable. Both keys
  require arrays of non-empty strings and a reason, and each key can be set once.
  Entrypoint globs and binary-name patterns are not accepted. Ordinary unused files
  must not be declared as entrypoints. Knip's default entry-export policy is unchanged.
- **Git sources:** cargo-deny's `sources.allow-git` declares known repository URLs
  with a reason. `unknown-git` and `unknown-registry` stay `deny`; the baseline also
  requires a `rev` specifier. None of those requirements can be changed through
  exceptions. Cargo-deny matches normalized host/path, not scheme, port, or commit,
  and `rev` checks specifier kind rather than hash length. The allowance is not
  approval of other revisions. Cargo.toml and Cargo.lock must pin reviewed full
  commits. The current parser allowance records why the fork is needed and when
  to remove it. Real-tool regressions reject unregistered repositories and missing,
  branch, or tag specifiers even for a registered repository.
- **Duplicate crates:** cargo-deny's `bans.skip` names one crate version, such as
  `syn@2.0.119`, with a reason. Each entry needs a non-empty `crate` and `reason`.
  `multiple-versions` stays `deny` for every other crate.
- **Advisories:** cargo-deny's `advisories.ignore` names one advisory, such as
  `RUSTSEC-2026-0192`, with a reason. Each entry needs a non-empty `id` and `reason`.
  Every other advisory stays denied, and so does `yanked`.
- **`--staged`:** the `skip` check and the `rules` check use the full file list.

The file cannot turn off a rule for the full project (`allow` is for listed paths), and it
cannot change a structlint limit. Generated code uses `.gitattributes`.

Settings that are the same in each project are in repoctl, not in the exception file.
For example, ruff allows `assert` in test files in each project.

## Output

repoctl captures the output of each tool. The engine reports an event when a job starts
and when it finishes. The report side receives the events on the main thread, and it
shows a tool-level view of them. The output of a tool is under a header:

```text
== ruff (12 files)
<stdout of ruff>
<stderr of ruff>
```

The report has two modes. repoctl chooses the mode from stdout: a terminal that handles
escape codes (`std::io::IsTerminal`, and `TERM` is not `dumb`) gets the terminal mode.
Anything else gets the plain mode. Tests capture stdout, so they use the plain mode.

**Terminal mode.** The `== repoctl` block prints first. Then repoctl shows one line for
each selected tool, in table order, and it redraws the lines in place (a tick of 100 ms
turns the spinner):

```text
== oxlint (672 files)
src/a.ts:3:1: ... [eslint(one-var)]

  ✓ oxfmt  0.4s
  ✗ oxlint  6.1s
  ⠋ tsc  8.2s  (2 of 3 dirs)
  · jscpd  waiting

  1 passed, 1 failed, 1 running, 1 waiting
```

When the last job of a tool finishes, and the tool failed or printed output, repoctl
erases the list, prints the output blocks of the tool, and draws the list again. At the
end the list stays with the final times, followed by `<N> passed, <N> failed in <time>`.
Problems of repoctl count as one failure. `NO_COLOR` turns off the colors. `repoctl fix`
shows `fixing: <tool>` while a fix command runs, and clears the line before the check.
The rendering of the list is a function of the tool states, the times, and the width.

**Plain mode.** There are no escape codes and no updates in place. repoctl prints the
output blocks of a tool when the tool finishes, so the order is the finish order.
After the last job it prints the summary lines in table order, as described below.
`repoctl fix` prints nothing new.

A run of a `Directory` tool has the directory in place of the number of files:
`== <tool name> (<directory>)`. The root directory is `.`. A long file list makes several
runs of one tool, and each run has its own header. A run that passes and prints nothing gets no header.
All output goes to stdout. Only the messages of exit status 2 go to stderr, as
`repoctl: <message>`. After the last run, repoctl prints one line for each selected
tool. The summary line of a tool is `failed` when one of its runs failed. The line
`repoctl: failed` follows when the `== repoctl` header printed a problem. When no
tool is selected, repoctl prints nothing and exits with 0. Example summary:

```text
ruff: failed
structlint: passed
typos: passed
```

repoctl does not parse the output of a tool. It uses only the exit status: 0 is a
pass, and other values are a failure. There is one exception. A tool with
`fails_on_output` fails when it exits with 0 and prints anything to stdout. repoctl looks
only at whether stdout is empty. The reason: deadcode reports dead code with exit status
0, and it has no flag to change this.

Exit status of repoctl:

| Status | Meaning                                                                                                                                                                      |
| ------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 0      | All selected tools passed                                                                                                                                                    |
| 1      | At least one tool failed                                                                                                                                                     |
| 2      | repoctl could not run: no Git repository, no mise, a toolchain that the project does not pin, a missing setup path, a failed install, or an exception file that is not valid |

## Commands

| Command                  | Effect                                                                                                                                                                                                                                                                                                                                                                                      |
| ------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `repoctl check`          | Runs the `check` command of each selected tool. Changes no file                                                                                                                                                                                                                                                                                                                             |
| `repoctl check --staged` | The same tool set, with the files of the next commit only. `Files` tools get only the staged files, and gitleaks runs one scan of the staged changes. A `Whole` tool, such as osv-scanner, runs when a staged file matches its globs, and then gets all its files                                                                                                                           |
| `repoctl fix`            | Writes the generated config files, runs the `fix` command of each selected tool, then runs `check`. The output of the fix commands is not printed. The exit status is the one of `check`                                                                                                                                                                                                    |
| `repoctl tools`          | Lists the selected tools, their versions, and the reason for each selection: `<name>: <version>, <N> files (<globs that matched>)`, or `<N> directories` for a `Directory` tool. The version of a built-in tool is `built in`, and of a `Project` tool `project`. Then it lists the tool or the reason of each category for each language that has a file: `<language>: <category>: <tool>` |
| `repoctl tools --all`    | Lists each tool of the table, for scripts: `<name>`, for a `Managed` tool `<name> <package> <version>` and a line `<name>:<runtime> <runtime> <version>` for each runtime package, and for a `Project` tool `<name> project` and a line `<name>:<package> <package> <version>` for each `pinned` package                                                                                    |
| `repoctl hook install`   | Writes the pre-commit hook. See [Git hooks and CI](#git-hooks-and-ci)                                                                                                                                                                                                                                                                                                                       |

`fix` runs the tools one at a time, in table order, because two tools can change the
same file. The table puts formatters before linters, so a linter sees the formatted
code. A later version can run some fixers in parallel. See
[Deferred options](#deferred-options).

## Distribution

1. After CI passes for a push to `main`, the release workflow sets the version to
   `0.0.<N>` from the commit count on `main` (`git rev-list --count HEAD`). It stamps the
   build manifest and lockfile without a version-bump commit, then builds `repoctl` for macOS
   (arm64 and x86-64) and Linux (arm64 and x86-64). A newer push cancels an in-progress run,
   and publication is idempotent after all archives and SHA-256 checksums are uploaded.
2. A project pins an exact published repoctl release in its `mise.toml`:

   ```toml
   [tools]
   "github:myang3577/repoctl" = "0.0.8"
   ```

3. The pin makes all machines and CI generate the same files. With `latest`, mise
   keeps any installed release, so `repoctl fix` on an old release undoes the files
   of a newer one. mise's 24-hour release delay does not apply to an exact release.
   A release changes the tool versions and settings together. To upgrade, change the
   pin, then run `repoctl fix` to write the new generated files. An agent fixes new
   failures in the same pull request.
4. A `task deps:update` task in this repository shows the latest version of each
   `Managed` tool with `mise latest <package>`. The table is then updated by hand.

## Git hooks and CI

- **Pre-commit hook:** `repoctl hook install` writes this file to the path that
  `git rev-parse --git-path hooks/pre-commit` prints. This path is correct in a
  worktree and with `core.hooksPath`.

  ```sh
  #!/bin/sh
  exec repoctl check --staged
  ```

  The path is relative to the current directory, as Git prints it. The command creates the
  `hooks` directory if it is missing, and sets the mode `0o755` on Unix. If the file
  has the same content, the command changes nothing and exits with 0. If a different
  pre-commit hook exists, the command stops with exit status 2 and does not change it.

- **CI:** runs `mise install`, then `repoctl check`. The same command runs locally and
  in CI.
- **Line endings:** each repository has `* text=auto eol=lf` in its root `.gitattributes`.
  repoctl does not check this, but oxfmt fails on CRLF files. See
  [Risks](#risks), item 7.

## Initial tool coverage

The language table starts with these entries. Most tools come from tft-ai. oxfmt for
Markdown, deptry, and osv-scanner are new. Each later tool needs a maturity check
before it is added. Each repository has `* text=auto eol=lf` in its root `.gitattributes`
(see [Risks](#risks), item 7).

| Language               | Format      | Lint               | Type check     | Dead code               | Unused dependencies | Dependency audit | Structure      |
| ---------------------- | ----------- | ------------------ | -------------- | ----------------------- | ------------------- | ---------------- | -------------- |
| Rust                   | rustfmt     | Clippy             | Clippy         | Clippy                  | cargo-machete       | cargo-deny       | structlint     |
| Python                 | ruff format | ruff               | ty             | vulture                 | deptry              | osv-scanner      | structlint     |
| TypeScript, JavaScript | oxfmt       | oxlint             | tsc            | knip                    | knip                | osv-scanner      | structlint     |
| Go                     | gofmt       | golangci-lint      | go-vet         | golangci-lint, deadcode | go-mod-tidy         | osv-scanner      | structlint     |
| Markdown               | oxfmt       | markdownlint-cli2  | Not applicable | Not applicable          | Not applicable      | Not applicable   | Not applicable |
| CSS                    | biome       | biome              | Not applicable | Not applicable          | Not applicable      | Not applicable   | Not applicable |
| JSON                   | oxfmt       | biome              | Not covered    | Not applicable          | Not applicable      | Not applicable   | Not applicable |
| YAML                   | oxfmt       | yamllint           | Not covered    | Not applicable          | Not applicable      | Not applicable   | Not applicable |
| GitHub Actions         | oxfmt       | actionlint, zizmor | actionlint     | Not applicable          | Not applicable      | Not covered      | Not applicable |
| TOML                   | oxfmt       | tombi              | tombi          | Not applicable          | Not applicable      | Not applicable   | Not applicable |
| HTML                   | oxfmt       | html-validate      | Not applicable | Not applicable          | Not applicable      | Not applicable   | Not applicable |

The maturity check of 2026-11-29 used the GitHub stars and the weekly downloads: yamllint
(3.5k stars, 6M PyPI downloads), actionlint (4.4k), ShellCheck (40k), zizmor (7.2k, 2.9M PyPI
downloads), tombi (1.2k, active), and html-validate (64 GitLab stars, 820k npm downloads).
v8r, which finds the SchemaStore schema of a JSON or YAML file by its name, failed the check
(45 stars, 6k downloads). It also validates against the `latest` schema of a tool, not the
schema of the pinned version, and it prints log lines on each run. Thus JSON and YAML have
no schema check. taplo (2.4k stars) also checks TOML schemas, but tombi is more active.

Tools that check all files: typos for spelling, gitleaks for secrets, jscpd for
duplicate code, and lychee for links. osv-scanner reads the lock files of Python,
TypeScript, and JavaScript, and `go.mod`. cargo-deny checks Rust advisories, yanked crates,
licenses, banned crates, and crate sources. osv-scanner does not read `Cargo.lock`, so that
each Rust advisory is reported one time.

| Tool                       | Source                                                                                                                                                                                                                                                                                                 |
| -------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| structlint                 | BuiltIn                                                                                                                                                                                                                                                                                                |
| rustfmt, Clippy            | Project. Clippy is a `Directory` tool with `CargoRoot` markers                                                                                                                                                                                                                                         |
| cargo-machete, cargo-deny  | Managed. `Directory` scope with `CargoRoot` markers. cargo-deny needs `cargo` on `PATH`, which the Rust pin of the project gives                                                                                                                                                                       |
| gitleaks                   | Managed (version 8.30.1). `Repository` scope: `gitleaks git`. With `--staged` one run of the staged changes. Otherwise the staged changes, the unstaged changes, and the commits that are not on the remote default branch (all commits without one), one job each                                     |
| jscpd                      | Managed. `Whole` scope, with the runtime `node`                                                                                                                                                                                                                                                        |
| biome                      | Managed (`npm:@biomejs/biome`), with the runtime `node`. `Files` scope, `--config-path` for the generated `biome.json`                                                                                                                                                                                 |
| yamllint                   | Managed (`pipx:yamllint`), with the runtime package `uv`. `Files` scope, `--strict` and `--config-file` for the generated `.yamllint.yml`                                                                                                                                                              |
| actionlint                 | Managed (`aqua:rhysd/actionlint`), with the runtime package ShellCheck. `Files` scope on `.github/workflows/`, with `-pyflakes=`                                                                                                                                                                       |
| zizmor                     | Managed (`aqua:zizmorcore/zizmor`). `Files` scope. `--offline`, `--no-ignores`, `--config` for the generated `zizmor.yml`, the `pedantic` persona                                                                                                                                                      |
| tombi                      | Managed (`aqua:tombi-toml/tombi`). `Files` scope, `tombi lint --error-on-warnings`. It downloads the SchemaStore catalog                                                                                                                                                                               |
| html-validate              | Managed (`npm:html-validate`), with the runtime `node`. `Files` scope, `--config` for the generated `.htmlvalidate.json`                                                                                                                                                                               |
| markdownlint-cli2          | Managed, with the runtime `node` and the file prefix `:`                                                                                                                                                                                                                                               |
| ruff format, ruff          | Managed. They share one generated `ruff.toml`, which repoctl writes and checks one time. `ruff format` runs first. The file has the `src` paths and the Python version of each `pyproject.toml`                                                                                                        |
| ty                         | Managed. `Directory` scope with the marker `pyproject.toml` and the setup path `.venv`                                                                                                                                                                                                                 |
| vulture                    | Managed (`pipx:vulture`), with the runtime package `uv`. `Whole` scope                                                                                                                                                                                                                                 |
| deptry                     | Project (toolchain `uv`). `Directory` scope with `pyproject.toml` markers, the setup path `uv.lock`, and the optional path `src`. An `allow` entry is an argument of the run                                                                                                                           |
| oxlint                     | Managed, with the runtime packages `node` and `npm:oxlint-tsgolint`. One run with `--type-aware`                                                                                                                                                                                                       |
| tsc, knip                  | Project, with the setup path `node_modules`. tsc is a `Directory` tool with `tsconfig.json` markers, knip with `PackageRoot`                                                                                                                                                                           |
| gofmt, go-vet, go-mod-tidy | Project (toolchain `go`). gofmt is a `Files` tool. The other two are `Directory` tools with `go.mod` markers. The checks are `gofmt -d`, `go vet ./...`, and `go mod tidy -diff`                                                                                                                       |
| golangci-lint              | Managed (version 2.15.0), `Directory` scope with `go.mod` markers. It runs with `--allow-parallel-runners`, because it locks a global cache and parallel runs in several directories would fail                                                                                                        |
| deadcode                   | Managed (`go:golang.org/x/tools/cmd/deadcode`), with the runtime `go`. `Directory` scope with `go.mod` markers, `fails_on_output`, and layout rules: `deadcode ./...` for a module with a `main` package, `deadcode -test ./...` for a module with `_test.go` files only, and no run for other modules |
| All other tools            | Managed                                                                                                                                                                                                                                                                                                |

deptry gives wrong results without the project environment and has no option for the
interpreter. Thus repoctl runs it as `uv run --locked --with deptry==<version> deptry
--no-ansi .` in each directory with a `pyproject.toml`, and the project must pin `uv` in
its `mise.toml`. repoctl pins the version of deptry in the command, and `repoctl tools
--all` lists it, so that `task deps:update` shows the latest version. deptry marks only
the top-level modules of the directories that it gets as first party. For a `src` layout
the root `.` alone reports the own package as a transitive dependency (`DEP003`). Thus
deptry has the optional path `src`: repoctl adds it as an argument when the directory
exists. A file in `src` is then scanned two times, and deptry reports a finding in it
two times. It was tested on a copy of tft-ai `python/`: `.` gave 31 false `DEP003`, and `.
src` gave none. With one unused and one missing dependency it reported both.

oxlint is not split in a native run and a type-aware run. oxlint reports a disable
directive as unused when the rule of the directive did not run in that run, so a split
makes each valid directive fail in one of the two runs. One run with `--type-aware` and
the runtime package `npm:oxlint-tsgolint` keeps the check for unused directives correct. The
project needs no `oxlint` package. oxlint also lints a JavaScript file that has no `tsconfig.json`.

### React, accessibility, and render rules of oxlint

The shared oxlint config has the plugins `react`, `jsx-a11y`, and `react-perf`. The
rules of these plugins are in the same categories as all other oxlint rules. repoctl
enables the categories `correctness`, `suspicious`, `pedantic`, `perf`, and `style`, so a large
set of rules is on without a rule list. The set was read with `oxlint --print-config` of
oxlint 1.93.0 and checked with probe files. The reasons for the plugins:

- A React project gets the hooks checks (`react/rules-of-hooks`, `react/exhaustive-deps`),
  the accessibility checks, and the render checks from the same tool, with no other linter.
- The shared config is the same in each project, as for all other tools.

The config turns off only three rules by name: `react/react-in-jsx-scope`, which is obsolete
with the automatic JSX runtime, and `react/hooks` and `react/exhaustive-effect-dependencies`,
which report the same faults as `react/rules-of-hooks` and `react/exhaustive-deps`, so each
fault gave two errors. Two rules have options: `react/jsx-props-no-spreading` with
`html: "ignore"` (spreading onto a DOM element is allowed, onto a component it fails), and
`react/jsx-max-depth` with `max: 5` (the default of 2 is too low for a real page).

Active through the categories, before the changes below (`react`, 66 rules): `capitalized-calls`,
`checked-requires-onchange-or-readonly`, `display-name`, `error-boundaries`, `exhaustive-deps`,
`exhaustive-effect-dependencies`, `forward-ref-uses-ref`, `function-component-definition`,
`globals`, `hook-use-state`, `hooks`, `iframe-missing-sandbox`, `immutability`,
`incompatible-library`, `jsx-boolean-value`, `jsx-curly-brace-presence`, `jsx-fragments`,
`jsx-handler-names`, `jsx-key`, `jsx-max-depth`, `jsx-no-comment-textnodes`,
`jsx-no-constructed-context-values`, `jsx-no-duplicate-props`, `jsx-no-script-url`,
`jsx-no-target-blank`, `jsx-no-undef`, `jsx-no-useless-fragment`, `jsx-pascal-case`,
`jsx-props-no-spread-multi`, `jsx-props-no-spreading`, `memo-dependencies`, `no-array-index-key`,
`no-children-prop`, `no-danger-with-children`, `no-deriving-state-in-effects`,
`no-did-mount-set-state`, `no-did-update-set-state`, `no-direct-mutation-state`,
`no-find-dom-node`, `no-is-mounted`, `no-namespace`, `no-object-type-as-default-prop`,
`no-redundant-should-component-update`, `no-render-return-value`, `no-set-state`,
`no-string-refs`, `no-this-in-sfc`, `no-unescaped-entities`, `no-unsafe`,
`no-unstable-nested-components`, `no-will-update-set-state`, `prefer-es6-class`,
`preserve-manual-memoization`, `purity`, `react-in-jsx-scope`, `refs`, `rules-of-hooks`,
`self-closing-comp`, `set-state-in-effect`, `set-state-in-render`, `state-in-constructor`,
`static-components`, `style-prop-object`, `use-memo`, `void-dom-elements-no-children`,
`void-use-memo`.

Active through the categories (`jsx-a11y`, 35 rules): `alt-text`, `anchor-has-content`,
`anchor-is-valid`, `aria-activedescendant-has-tabindex`, `aria-props`, `aria-proptypes`,
`aria-role`, `aria-unsupported-elements`, `autocomplete-valid`, `click-events-have-key-events`,
`control-has-associated-label`, `heading-has-content`, `html-has-lang`, `iframe-has-title`,
`img-redundant-alt`, `interactive-supports-focus`, `label-has-associated-control`, `lang`,
`media-has-caption`, `mouse-events-have-key-events`, `no-access-key`,
`no-aria-hidden-on-focusable`, `no-autofocus`, `no-distracting-elements`,
`no-interactive-element-to-noninteractive-role`, `no-noninteractive-element-interactions`,
`no-noninteractive-element-to-interactive-role`, `no-noninteractive-tabindex`,
`no-redundant-roles`, `no-static-element-interactions`,
`role-has-required-aria-props`, `role-supports-aria-props`, `scope`, `tabindex-no-positive`.

Active through the categories (`react-perf`, 4 rules): `jsx-no-jsx-as-prop`,
`jsx-no-new-array-as-prop`, `jsx-no-new-function-as-prop`, `jsx-no-new-object-as-prop`.

Enabled by name, from the `restriction` category, which is off:

- `react/no-multi-comp`: one component for each file.
- `react/only-export-components`: Vite fast refresh needs a file that exports components
  only. It has the strict default (no `allowConstantExport`). It does not contradict an
  enabled rule.
- `react/jsx-filename-extension` with `.tsx` and `.jsx`: JSX only in these files. The
  default of the rule is `.jsx` only, which rejects each `.tsx` file.
- `react/button-has-type`: a button without a type submits a form.
- `react/no-danger`: `dangerouslySetInnerHTML` is an XSS risk.
- `react/no-clone-element` and `react/no-react-children`: these APIs hide the data flow.
- `react/no-unknown-property`: finds `class` and `tabindex` in JSX.
- `react/prefer-function-component`: a class is still allowed for an error boundary.
- `react/rule-suppression`: a suppression of a hooks rule hides a bug.
- `jsx-a11y/anchor-ambiguous-text`: a link text such as "click here" is not clear.

Left off:

- `jsx-a11y/prefer-tag-over-role`: design-system widgets that follow the WAI-ARIA patterns, such
  as a styled combobox or listbox, cannot use native elements without losing their design. The
  rule has no options. The other a11y rules still check ARIA widgets.
- `react/forbid-component-props`, `react/forbid-dom-props`, and `react/forbid-elements`:
  they do nothing without a list that is specific to a project.
- `react/jsx-no-literals`: it flags each text in JSX. It is only for projects with i18n.
- `react/invariant`, `react/syntax`, `react/todo`, and `react/unsupported-syntax`: these
  report the diagnostics of the React Compiler. For example `todo` flags a getter in an
  object literal, which is valid code.
- `react/require-render-return`: nursery rule for class components.

#### Per-path rules

A `rules` entry of oxlint with `files` makes an entry in `overrides`. It goes after the
overrides of repoctl, because the last matching override wins. An override replaces the
options of a rule. Thus repoctl merges the global entry for the same key into each override,
so no global restriction is lost on the scoped files. For `no-restricted-imports`, the `paths`
and `patterns` arrays are joined, global first. For `no-restricted-globals`, the lists are
joined, global first. For `no-restricted-types`, the `types` maps are joined, and the entry
with `files` wins for the same type name. The severity and the other options are those of
the entry with `files`. Options that are not an object cannot be merged and are an error.
When the `files` of two different entries overlap, the last entry wins. Two entries with the
same key and the same `files` are an error. A `files` glob that matches no tracked file is an
error, as for `skip`. `files` is allowed only for tools with a JSON config.

An import boundary uses `eslint/no-restricted-imports` with `patterns`, not resolved-path
zones. oxlint 1.93.0 has no `import/no-restricted-paths`. A pattern group such as
`**/features/**` matches the text of the import path, so `../features/x/Thing` matches, and
an alias such as `@/features/x` matches only when a pattern lists it. The rule never resolves
a path, so it needs no TypeScript path mapping.

Knip configuration is generated separately for each package root. Each discovered
`package.json` gets a workspace with an explicit `project` list of owned JavaScript and
TypeScript files and CSS files. Knip follows the imports of a compiled extension only when
`project` lists a file with it, so CSS must be listed for plugins such as Tailwind to count
`@import "tailwindcss";` as a use. `repoctl fix` runs Knip with `--fix-type exports,types`:
Knip cannot see every use of a dependency, so the fix pass never removes one.
Empty lists remain empty; the generator does not promote every file to an entrypoint. Knip
interprets workspace keys as globs; directory names with glob
characters are rejected because escaping them does not preserve Knip's workspace
discovery semantics. Source file paths are escaped as literal patterns.
A root report filter permits only discovered files, including package
manifests, and excludes repoctl-generated configuration files so writing them does not
create drift. File additions and removals require regeneration, also for staged checks.

Knip can add plugin project patterns and follow imports outside these lists. The report
filter does not prevent that analysis: generated routes can still connect authored code,
and dependencies used by imported files can still count as used. This is not a strict
file-loading sandbox. The filter prevents reports for Git-ignored, generated, and
vendored files without excluding owned source or package dependency findings.

A project must have `typescript` and `knip` in its `node_modules` for tsc and knip, and its
`mise.toml` must pin node. repoctl runs them as `npx --no -- <tool>` through `mise x --`. This
finds the binary for the npm, pnpm, and yarn layouts.

Go notes:

1. `gofmt -d` exits with 1 when a file differs, and `gofmt -l` exits with 0. Thus the
   check is `gofmt -d`.
2. deadcode reports dead code with exit status 0. `fails_on_output` turns any output
   into a failure. deadcode starts the analysis at the `main` packages only, and with
   `-test` also at the tests. The layout rules of deadcode choose the command for each
   module, in this order:
   1. A `.go` file that is not a `_test.go` file has the package clause `main`: run
      `deadcode ./...`.
   2. Else the module has a `_test.go` file: run `deadcode -test ./...`, so that a library
      module with tests works.
   3. Else deadcode does not run, because it has no start for the analysis and fails with
      `deadcode: no main packages`. golangci-lint already runs staticcheck, because its
      config enables all linters.

   A file does not count when the Go tool ignores it: a path element between the module
   directory and the file, or the file name, is `testdata` or `vendor`, or starts with `.` or
   `_`. A
   non-test file with a `//go:build ignore` line before its package clause does not count
   for the `main` rule. This is the only build constraint that repoctl evaluates. repoctl
   reads each file only up to its package clause. See [Risks](#risks), item 11.

3. The `go:` backend of mise runs `go install`, which needs `go` on `PATH` during the
   install. Thus deadcode has the runtime package `go`, which repoctl installs in the same
   `mise install` command. deadcode then runs with that Go and not with the Go of the
   project. A module that needs a newer Go gets it through the toolchain switch of Go.
   golangci-lint is a release binary and uses the `go` of the project on `PATH`, which the
   `go` pin gives.
4. The golangci-lint config enables all linters (`linters: default: all`), so `unused`
   stays on, and no linter is disabled. This also enables the deprecated linters `wsl`
   with `wsl_v5`, and `gomodguard` with `gomodguard_v2`. They only warn, and code can
   satisfy both of each pair. depguard denies all non-standard imports by default. The
   generated config gives it one rule in lax mode, with a deny list for `io/ioutil` and
   `github.com/pkg/errors`. Lax mode allows all other imports. The config has no rule
   keys.
5. The check for other config files names `.golangci.yml`, `.golangci.yaml`,
   `.golangci.toml`, and `.golangci.json`. The generated file is `.golangci.yml`, from the
   embedded file `golangci.repoctl.yml`.

Other candidates: shellcheck and shfmt for shell, actionlint for GitHub workflows, and
a YAML linter. oxfmt also formats YAML, TOML, and JSON.

## Adding a language

A new language changes these files, in this order. Go is the first language that was added
by this list.

1. The tool table (`crates/repoctl/src/tools/table/`): one entry for each new tool, in a
   file by language. Add the language to the globs of the tools for all files that need
   them (osv-scanner, structlint, jscpd and its `format` list).
2. The language table (`crates/repoctl/src/tools/languages.rs`): one entry for the
   language.
3. `crates/repoctl/src/tools/configs/`: one file for each tool that has a config file,
   named `<tool>.repoctl.<ext>`.
4. structlint: the grammar crate in `crates/structlint/Cargo.toml`, the syntax table in
   `src/lang/`, the extension in `src/lang/mod.rs`, the tests in `tests/checks/`, and
   `crates/structlint/README.md`.
5. The list of configured tools in the root `README.md`.
6. This document, when a rule changes.
7. The fixture repository and its tests: a module that passes every check in
   `crates/repoctl/tests/fixtures/`, a failing case that the test writes at run time, and
   the command-line tests in `crates/repoctl/tests/cli/`.

Also pin the toolchain of the language in `mise.toml` when the project uses a `Project`
tool.

## Plan

Each step is one pull request. The pull requests form a stack in this order.

1. The structlint `file-length` rule counts code lines only.
2. The `repoctl` crate: file discovery, selection, `check`, `tools`, `fix`, the report,
   structlint as a built-in tool, `Managed` and `Project` tools, generated config files,
   ruff as the first tool, and `task deps:update`.
3. `check --staged`, `hook install`, the exception file, and the release workflow.
4. The tools for all files (typos, gitleaks, jscpd, lychee), the Rust tools, the Markdown
   tools, and the language table.
5. The TypeScript and JavaScript tools.
6. The Python tools.
7. The root README lists the tools of each language.
8. Go support: the Go tools, the language entry, the `fails_on_output` property, the
   `Coverage::Tools` list, structlint for Go, and the section `## Adding a language`. This
   step is the dry run for a new language.

Two later steps are not in this stack, and each is also one pull request:

1. Publish the first release.
2. Move tft-ai and poe-ai to repoctl, one repository at a time.

## Risks

1. **First run.** The first run in a new environment installs each selected tool, and
   takes longer.
2. **Tool behavior.** Some tools can read project config files even with an explicit
   config path. Each new tool needs a test for this, as ruff has.
3. **oxfmt and osv-scanner on real repositories.** Both ran on this repository and on
   tft-ai on 2026-11-12. osv-scanner found no advisory in `Cargo.lock` of this repository
   and in `crates/Cargo.lock`, `python/uv.lock`, and `app/pnpm-lock.yaml` of tft-ai. oxfmt
   formats Markdown, and its output passes markdownlint-cli2 with one exception: oxfmt
   joins a wrapped line when the next line starts with a number and a period, such as
   `2. The message`. The joined line can be longer than 100 characters, and
   markdownlint-cli2 then reports it. The fix is to wrap the text in another place. tft-ai
   has this pattern in two files. osv-scanner reads `go.mod` and not `go.sum`: tested with
   osv-scanner 2.7.1, `osv-scanner scan source go.sum` prints "No package sources found"
   and exits with 128, and `scan source go.mod` reports advisories (five for
   `golang.org/x/text` 0.3.0) and exits with 1. Thus the Go globs of osv-scanner have
   `**/go.mod`.
4. **osv-scanner and cargo-deny need the network.** They also need it in the pre-commit
   hook. Without the network the hook fails with the error of the tool.
5. **Other config files.** oxfmt reads `.editorconfig` with an explicit config path, and
   repoctl does not check this file. markdownlint-cli2 cannot stop its search for
   config files. In the tests, a file in a subdirectory and a file above the repository
   did not change the result, and the check for other config files covers the files
   inside the repository.
6. **Scope of gitleaks.** gitleaks scans changes, not files. It does not scan untracked
   files, or commits that are on the remote default branch. A secret that is already in
   the history of the default branch needs a one-time scan (see the onboarding). CI must
   fetch the default branch (for example `fetch-depth: 0`) and set `origin/HEAD` to it with
   `git remote set-head origin <branch>`, because `actions/checkout` does not create
   `origin/HEAD`. Without it, the run scans all commits that it has. `--auto` asks the
   remote, and that fails in a private repository when the checkout keeps no credentials.
7. **Line endings.** oxfmt formats with LF and has no `auto` line-ending mode. Each
   repository must have `* text=auto eol=lf` in its root `.gitattributes`. repoctl does
   not check it. On Windows with `core.autocrlf=true` and no such rule, `oxfmt --check`
   fails on each Markdown file.
8. **ty checks nested projects.** A parent directory run of ty also checks the files of a
   nested directory with its own `pyproject.toml`.
9. **`uv run --locked` changes the environment.** The deptry run syncs `.venv` of the
   project, and it can build the project, such as the maturin extension of tft-ai. The
   first run can be slow. It changed only files that Git ignores. On a copy of tft-ai
   with a cold uv cache, the first run took 7.5 seconds and the second run 0.28 seconds.
   repoctl does not add `--no-sync`.
10. **vulture installs through uv.** The `pipx:` backend of mise needs uv to install.
    mise does not activate a uv that no config names. Thus repoctl installs the runtime
    packages first, one by one, and then each tool in one command with its runtime
    packages, such as `mise install uv@0.13.7 pipx:vulture@2.16`. A separate `mise install
    pipx:vulture@2.16` fails with "pipx is required". It was tested with clean mise
    directories and a `PATH` without uv.
11. **Build constraints of Go.** repoctl evaluates only `//go:build ignore`. Other build
    constraints are not evaluated. A `main` file that builds only with a tag can select
    `deadcode ./...` and fail with `no main packages`. A test file does not change this
    choice, and an exception cannot skip a `Directory` tool. The fix is one of these: give the
    file the constraint `//go:build ignore`, move it below a directory that is named
    `testdata` or that starts with `_`, or add a `main` file that builds on all platforms.
12. **Version of gitleaks.** gitleaks 8.19.0 deprecated `detect` and `protect`, and 8.30.1
    hides them. A new gitleaks version can remove commands or change `git`. A version update must
    check the `git` command, and what `--pre-commit` and `--staged` scan.

## Deferred options

These options are accepted for a later version. They are not in the plan.

- **Parallel fixers with a conflict check.** Before the run, repoctl compares the file
  sets of the selected fixers. A `Files` tool has its matching files. A `Directory`
  tool has the files in its marker directory that match its globs. A fixer waits for each
  earlier fixer in table order whose file set overlaps its own. Other fixers run at the
  same time, so fixers of different languages run in parallel. This needs no file
  locks, because the file sets are known before the run. Each tool must change only
  the files in its set. A tool that writes other files, such as a lockfile, must add
  those files to its set.

## Appendix: Rejected decisions

- **hk as the runner:** hk needs Pkl as an extra configuration language in each
  project. It also leaves the install of each tool to the project, and repoctl
  installs each tool only when the tool runs.
- **Trunk:** a company controls it, each repository needs a `trunk.yaml`, and its
  shared plugin repositories must be public.
- **MegaLinter:** each run starts a Docker container of several gigabytes. This is too
  slow for a pre-commit hook.
- **One output format for all tools:** it needs a parser for each tool, and a tool
  upgrade can break the parser. The native output also has more context for agents.
- **`ruff --isolated` with a config file:** ruff rejects the two together. An explicit
  `--config <path>` already ignores the project config files.
- **A doc comment limit of 3 lines:** it conflicts with the Clippy `# Errors` and
  `# Panics` sections and with Python multi-line docstrings.
- **Cohesion metrics such as LCOM:** they are complex and give many false results on
  Rust modules and test files.
- **Config files that each project copies by hand:** copies drift. tft-ai has two
  different copies of its Clippy lint table. repoctl generates the files and checks
  them on each run.
- **Config files only in a user cache:** editors and direct tool runs do not see
  them, so their results differ from `repoctl check`.
- **Clippy lint levels as command flags:** rust-analyzer and a direct `cargo clippy`
  do not see them.
- **Tool config files of the project for the `rules` entries:** repoctl would need a
  parser for each format to find settings that weaken a rule, and the files cannot
  require a reason. The exception file adds entries to the generated files.
- **lefthook or another hook manager:** it is a second tool to pin and configure in
  each project. repoctl already selects the tools and the files, so the hook is one
  command.
- **Stash unstaged changes in `check --staged`:** it changes the working tree of the
  user, and a failed restore can lose changes. repoctl fails in place of a stash.
- **A review rule for splits in repoctl:** it belongs in the agent instructions of
  each project. The `file-length` rule counts code lines only, and the help text of
  each rule forbids deleting comments or tests.
