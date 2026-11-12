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
   the run with exit status 2. repoctl never skips a check, because a skipped check
   looks like a passed check. When there is a choice, repoctl requires more from the
   project, not less.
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
  H --> I[Print under headers<br/>in table order]
  I --> J[Summary and<br/>exit status]
```

One run has these steps:

1. Find the repository root and list its files.
2. Remove generated and vendored files.
3. Select each tool whose globs or markers match.
4. Check that the generated config file of each selected tool is up to date.
5. Run the selected tools in parallel. mise installs a missing tool first.
6. Print the output of each tool under a header, in table order.
7. Print a summary, and exit with 0, 1, or 2.

## Components

The repository is a Cargo workspace with two crates.

| Crate                                          | Kind               | Purpose                                                       |
| ---------------------------------------------- | ------------------ | ------------------------------------------------------------- |
| [`structlint`](../crates/structlint/README.md) | Library and binary | Structure limits for Rust, Python, JavaScript, and TypeScript |
| `repoctl`                                      | Binary             | The runner. It uses structlint as a library                   |

The `repoctl` crate has these modules:

| Module       | Responsibility                                                            |
| ------------ | ------------------------------------------------------------------------- |
| `cli`        | Parses the command line                                                   |
| `files`      | Lists the files and removes generated and vendored files                  |
| `tools`      | The tool table, the language table, and the embedded config files         |
| `select`     | Matches the files to the tools                                            |
| `config`     | Checks, writes, and compares the generated config files                   |
| `run`        | Installs the tools, builds and runs each command, and captures its output |
| `report`     | Prints the headers, the output, and the summary                           |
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
    /// Files that select the tool and that it checks, such as "**/*.py".
    globs: &'static [&'static str],
    /// How the tool gets its files.
    scope: Scope,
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
    /// Paths that must exist in the working directory before the tool runs.
    setup: &'static [Setup],
}

/// The placeholder element of a command. repoctl replaces it with the config
/// arguments of the tool: the flag and the path, as two arguments.
const CONFIG: &str = "{config}";

enum Source {
    /// repoctl installs the tool through mise at this exact version.
    Managed {
        package: &'static str,
        version: &'static str,
        /// Packages that the tool needs at run time, such as `node` for an `npm:` tool.
        /// repoctl pins them too.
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
    },
    /// The tool runs inside repoctl, such as structlint. The value says which one.
    BuiltIn(BuiltIn),
}

struct Package {
    name: &'static str,
    version: &'static str,
}

enum Scope {
    /// repoctl appends the matching files to the command.
    Files,
    /// The tool runs one time in each directory that has a marker file.
    Directory {
        /// Files that select the tool and name its directories, such as "Cargo.toml".
        markers: &'static [&'static str],
        /// The files in a marker directory that the tool checks. They decide which
        /// tools `--staged` runs, and they feed the coverage test.
        globs: &'static [&'static str],
    },
}

struct Config {
    /// The file content. `include_str!` embeds it in the binary.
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

A tool with `ConfigPass::Flag` has exactly one `CONFIG` in `check` and one in `fix`. A
placeholder is needed because the flag does not always go after the command. For
example, cargo-deny needs `--config` before its `check` subcommand. A unit test checks
the count.

`package` is a mise tool name, such as `ruff`, `npm:markdownlint-cli2`, or
`github:owner/repo`. The table pins one exact version for each tool. The order of the
table is the order of the output, and the order of `fix`. The config files are in
`crates/repoctl/src/tools/configs/`.

Example entry:

```rust
Tool {
    name: "ruff",
    source: Source::Managed { package: "ruff", version: "0.17.4", runtime: &[] },
    globs: &["**/*.py", "**/*.pyi"],
    scope: Scope::Files,
    check: &["ruff", "check", "--no-fix", CONFIG],
    fix: Some(&["ruff", "check", "--fix", CONFIG]),
    config: Some(Config {
        content: include_str!("configs/ruff.toml"),
        path: "ruff.toml",
        pass: ConfigPass::Flag("--config"),
    }),
    others: &["ruff.toml", ".ruff.toml", "pyproject.toml:tool.ruff"],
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
    format: Coverage,
    lint: Coverage,
    type_check: Coverage,
    dead_code: Coverage,
    unused_dependencies: Coverage,
    dependency_audit: Coverage,
    structure: Coverage,
}

enum Coverage {
    /// The name of an entry in the tool table.
    Tool(&'static str),
    /// The category does not apply, such as type checks for Markdown.
    NotApplicable { reason: &'static str },
}
```

The type has no default value. A new language that does not set a category does not
compile. A category that does not apply must have a reason, so that a reviewer sees
the decision in the diff.

A unit test checks each entry:

1. Each `Coverage::Tool` names an entry in the tool table.
2. The globs of that tool match the globs of the language.

Tools that check all files, such as typos and gitleaks, are not part of a language.
The tool table lists them, and they run in each repository.

### Files that no language covers

A file is covered when a language selects it, or when its file type is in the list of
types that are not source code, such as `.png`, `.lock`, and `.txt`. When a
repository has a file that is not covered, repoctl stops with exit status 2 and lists
the files. The fix is to add the language to repoctl, or to mark the file as
generated or vendored in `.gitattributes`.

## Selection

1. repoctl compiles the globs of each tool with the `globset` crate. structlint
   already uses this crate through `ignore`.
2. A `Files` tool is selected when at least one file matches its globs. Its file list
   is the matching files.
3. A `Directory` tool is selected when at least one file matches its `markers`. It runs
   one time in the directory of each matching marker. For example, Clippy runs in
   each directory that has a `Cargo.toml` with a `[workspace]` table, or a
   `Cargo.toml` that is not part of a workspace.
4. The generated config files of all tools are not matched. A tool is never selected
   for its own config file, such as `ruff.toml`.
5. The exception file can remove paths from the file list of one tool. See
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

Before the runs, repoctl installs each selected `Managed` tool with
`mise install <package>@<version>`, at most one for each CPU core at the same time.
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

The pin is valid when the result has an entry whose `source.path` is a `mise.toml`
inside the repository. The result is `[]` when nothing pins the tool. A pin in the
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
`hint` of that path.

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

- **Working directory:** the repository root for `Files` tools, and the marker
  directory for `Directory` tools.
- **File arguments:** paths are relative to the working directory. repoctl splits a
  long list into batches, so that each command line stays below the limit of the
  platform. The Windows limit is 32,767 characters, and it is the smallest. repoctl
  uses 32,000 on Windows and 256 KiB on other platforms, and on Unix it subtracts the
  size of the environment. Each argument counts as its length plus 3. The fixed part
  counts too: the `mise x` prefix, the command, and the config arguments. Each batch
  is one run.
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
   the working directory of the tool. The first line says that repoctl generates the
   file, when the file format has comments.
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
   embedded content with LF. `repoctl fix` first
   writes the generated files, then runs the fix commands one at a time, then runs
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
     `tsconfig.json`. The embedded file `configs/tsconfig.json` holds the required
     compiler options, such as `"strict": true`. An option with a different value
     stops the run.
   - **Rust lints:** Clippy reads lint levels from the `[workspace.lints]` or `[lints]`
     table of `Cargo.toml`. repoctl checks that the table has each lint level of
     repoctl, at the same or a higher level. It also checks that each workspace
     member has `[lints] workspace = true`. The lint levels are not passed as flags,
     so rust-analyzer and a direct `cargo clippy` use the same levels. An
     `#[expect(..., reason = "...")]` attribute in the code still applies to one
     item.

   A new tool that reads a project file needs one of these two methods: a generated
   file, or a check of the project file.

7. **Flags.** A tool without a config file gets its settings as flags in the `check`
   and `fix` commands of its entry. An editor does not see these flags, so a tool
   with a config file is preferred.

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
| `words`    | Words that typos accepts               | `dota`, and Riot IDs such as `DA_HerosEntrance18`               |
| `skip`     | Paths that one tool does not get       | `data/snapshots/` for typos, because it is raw third-party data |
| `licenses` | Extra licenses that cargo-deny accepts | `Unicode-3.0` for `unicode-ident`                               |
| `rules`    | Stricter rules for one tool            | Clippy `disallowed-types` for `HashMap`, for replay             |

```toml
[[words]]
word = "dota"
reason = "Game name"

[[skip]]
tool = "typos"
path = "data/snapshots/"
reason = "Raw third-party data must stay unchanged"
```

Rules for each kind:

- **`skip`:** the path is relative to the root. A trailing `/` means a directory. The
  path is removed from the file list of that tool only. An unknown tool, or a path that
  matches no file of the repository, stops repoctl with exit status 2, because a stale
  exception must be removed.
- **`rules`:** each tool has a list of allowed keys in its table entry (`rule_keys`). The
  list has only keys that make the tool stricter. repoctl adds the value at the dotted
  key to the generated config, then the drift check compares the result. A key that is
  not in the list, or that the embedded config of repoctl already has, stops repoctl
  with exit status 2. Several entries for the same key are merged in file order: arrays
  are joined, tables are joined, and any other value or any inner key can be set only one
  time. Entries for the same key with different types are an error. The generated file
  keeps the embedded content and its comments. repoctl adds the new keys as tables at
  the end.
- **`--staged`:** the `skip` check and the `rules` check use the full file list.

The file cannot turn off a rule for the full project, and it cannot change a
structlint limit. Generated code uses `.gitattributes`.

Settings that are the same in each project are in repoctl, not in the exception file.
For example, ruff allows `assert` in test files in each project.

## Output

repoctl captures the output of each tool. When all tools finish, it prints the output
of each tool in table order, under a header:

```text
== ruff (12 files)
<stdout of ruff>
<stderr of ruff>
```

A run of a `Directory` tool has the directory in place of the number of files:
`== <tool name> (<directory>)`. A long file list makes several runs of one tool, and
each run has its own header. A run that passes and prints nothing gets no header.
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
pass, and other values are a failure.

Exit status of repoctl:

| Status | Meaning                                                                                                                                                                                                      |
| ------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 0      | All selected tools passed                                                                                                                                                                                    |
| 1      | At least one tool failed                                                                                                                                                                                     |
| 2      | repoctl could not run: no Git repository, no mise, a toolchain that the project does not pin, a missing setup path, a file that no language covers, a failed install, or an exception file that is not valid |

## Commands

| Command                  | Effect                                                                                                                                                                                   |
| ------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `repoctl check`          | Runs the `check` command of each selected tool. Changes no file                                                                                                                          |
| `repoctl check --staged` | The same, with the files of the next commit only                                                                                                                                         |
| `repoctl fix`            | Writes the generated config files, runs the `fix` command of each selected tool, then runs `check`. The output of the fix commands is not printed. The exit status is the one of `check` |
| `repoctl tools`          | Lists the selected tools, their versions, and the reason for each selection: `<name>: <version>, <N> files (<globs that matched>)`. The version of a built-in tool is `built in`         |
| `repoctl tools --all`    | Lists each tool of the table, for scripts: `<name>`, and for a `Managed` tool `<name> <package> <version>`                                                                               |
| `repoctl hook install`   | Writes the pre-commit hook. See [Git hooks and CI](#git-hooks-and-ci)                                                                                                                    |

`fix` runs the tools one at a time, in table order, because two tools can change the
same file. The table puts formatters before linters, so a linter sees the formatted
code. A later version can run some fixers in parallel. See
[Deferred options](#deferred-options).

## Distribution

1. A release workflow runs when a `v*` tag is pushed. It builds `repoctl` for macOS
   (arm64 and x86-64), Linux (arm64 and x86-64), and Windows (x86-64). It uploads one
   archive for each target to the GitHub release.
2. A project pins repoctl in its `mise.toml`:

   ```toml
   [tools]
   "github:myang3577/repoctl" = "0.1.0"
   ```

3. A release changes the tool versions and the settings together. To upgrade, a
   project changes one version and runs `repoctl fix`, which writes the new generated
   files. An agent fixes the new failures in the same pull request.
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

## Initial tool coverage

The language table starts with these entries. Most tools come from tft-ai. oxfmt for
Markdown, deptry, and osv-scanner are new. Each later tool needs a maturity check
before it is added.

| Category            | Rust          | Python      | TypeScript, JavaScript | Markdown          |
| ------------------- | ------------- | ----------- | ---------------------- | ----------------- |
| Format              | rustfmt       | ruff format | oxfmt                  | oxfmt             |
| Lint                | Clippy        | ruff        | oxlint                 | markdownlint-cli2 |
| Type check          | Clippy        | ty          | tsc                    | Not applicable    |
| Dead code           | Clippy        | vulture     | knip                   | Not applicable    |
| Unused dependencies | cargo-machete | deptry      | knip                   | Not applicable    |
| Dependency audit    | osv-scanner   | osv-scanner | osv-scanner            | Not applicable    |
| Structure           | structlint    | structlint  | structlint             | Not applicable    |

Tools that check all files: typos for spelling, gitleaks for secrets, jscpd for
duplicate code, and lychee for links. osv-scanner reads the lockfiles of all three
languages. cargo-deny checks Rust licenses, banned crates, and crate sources. Its
advisory check is off, so that each advisory is reported one time.

| Tool            | Source                                                                                 |
| --------------- | -------------------------------------------------------------------------------------- |
| structlint      | BuiltIn                                                                                |
| rustfmt, Clippy | Project                                                                                |
| ty              | Managed. `Directory` scope with the marker `pyproject.toml` and the setup path `.venv` |
| oxlint          | Managed. Type-aware oxlint is Project                                                  |
| tsc, knip       | Project, with the setup path `node_modules`                                            |
| All other tools | Managed                                                                                |

Other candidates: shellcheck and shfmt for shell, actionlint for GitHub workflows, and
a YAML linter. oxfmt also formats YAML, TOML, and JSON.

## Plan

Each step is one pull request. The pull requests form a stack in this order.

1. The structlint `file-length` rule counts code lines only.
2. The `repoctl` crate: file discovery, selection, `check`, `tools`, `fix`, the report,
   structlint as a built-in tool, `Managed` and `Project` tools, generated config files,
   ruff as the first tool, and `task deps:update`.
3. `check --staged`, `hook install`, the exception file, and the release workflow.
4. The tools for all files (typos, gitleaks, jscpd, lychee), the Rust tools, the Markdown
   tools, the language table, and the check for files that no language covers.
5. The TypeScript and JavaScript tools.
6. The Python tools.
7. The root README lists the tools of each language.

Two later steps are not in this stack, and each is also one pull request:

1. Publish the first release.
2. Move tft-ai and poe-ai to repoctl, one repository at a time.

## Risks

1. **Private repository.** The mise `github` backend needs a token to download a
   release from a private repository. Each machine and CI job then needs
   `GITHUB_TOKEN`.
2. **First run.** The first run in a new environment installs each selected tool, and
   takes longer.
3. **Tool behavior.** Some tools can read project config files even with an explicit
   config path. Each new tool needs a test for this, as ruff has.
4. **Not yet tested.** The oxfmt documentation lists Markdown as a native format, and
   osv-scanner lists the lockfiles that it reads. Neither was run on a repository of
   this project. The pull request that adds each tool tests it on tft-ai.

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
- **Public repository.** A public repoctl repository removes the need for
  `GITHUB_TOKEN`. See [Risks](#risks).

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
