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

## Overview

```mermaid
flowchart TD
  A[repoctl check] --> B[git ls-files]
  B --> C[git check-attr:<br/>remove generated]
  C --> D[Match globs<br/>and markers]
  D --> E[Selected tools]
  E --> F[Write config files<br/>to the cache]
  F --> G[mise x tool@version<br/>-- command files]
  G --> H[Capture output]
  H --> I[Print under headers<br/>in table order]
  I --> J[Summary and<br/>exit status]
```

One run has these steps:

1. Find the repository root and list its files.
2. Remove generated and vendored files.
3. Select each tool whose globs or markers match.
4. Write the config file of each selected tool to the cache directory.
5. Run the selected tools in parallel. mise installs a missing tool first.
6. Print the output of each tool under a header, in table order.
7. Print a summary, and exit with 0, 1, or 2.

## Components

The repository is a Cargo workspace with two crates.

| Crate | Kind | Purpose |
| --- | --- | --- |
| [`structlint`](../crates/structlint/README.md) | Library and binary | Structure limits for Rust, Python, JavaScript, and TypeScript |
| `repoctl` | Binary | The runner. It uses structlint as a library |

The `repoctl` crate has these modules:

| Module | Responsibility |
| --- | --- |
| `files` | Lists the files and removes generated and vendored files |
| `tools` | The tool table and the embedded config files |
| `select` | Matches the files to the tools |
| `run` | Builds and runs each command, and captures its output |
| `report` | Prints the headers, the output, and the summary |
| `exceptions` | Reads and validates the project exception file |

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
    /// Files that select the tool when it checks a project, such as "Cargo.toml".
    markers: &'static [&'static str],
    /// How the tool gets its files.
    scope: Scope,
    /// The check command. It must not change files.
    check: &'static [&'static str],
    /// The fix command, or None if the tool cannot fix.
    fix: Option<&'static [&'static str]>,
    /// The embedded config file and the flag that passes it, if the tool has one.
    config: Option<Config>,
    /// Paths that must exist in the working directory before the tool runs.
    setup: &'static [Setup],
}

enum Source {
    /// repoctl installs the tool through mise at this exact version.
    Managed { package: &'static str, version: &'static str },
    /// The project supplies the tool, such as Clippy from its Rust toolchain.
    /// `toolchain` is the mise tool that the project's mise.toml must pin, such as "rust".
    Project { toolchain: &'static str, install_hint: &'static str },
    /// The tool runs inside repoctl, such as structlint.
    BuiltIn,
}

enum Scope {
    /// repoctl appends the matching files to the command.
    Files,
    /// The tool runs one time in the directory of each marker file.
    Directory,
}

struct Config {
    /// The file content. `include_str!` embeds it in the binary.
    content: &'static str,
    /// The file name in the cache, such as "ruff.toml".
    file_name: &'static str,
    /// The flag before the path, such as "--config".
    flag: &'static str,
}

struct Setup {
    /// A path relative to the working directory, such as "node_modules".
    path: &'static str,
    /// The step that creates the path, such as "Run the package install".
    hint: &'static str,
}
```

`package` is a mise tool name, such as `ruff`, `npm:markdownlint-cli2`, or
`github:owner/repo`. The table pins one exact version for each tool. The order of the
table is the order of the output, and the order of `fix`.

Example entry:

```rust
Tool {
    name: "ruff",
    source: Source::Managed { package: "ruff", version: "0.14.0" },
    globs: &["**/*.py", "**/*.pyi"],
    markers: &[],
    scope: Scope::Files,
    check: &["ruff", "check", "--no-fix"],
    fix: Some(&["ruff", "check", "--fix"]),
    config: Some(Config {
        content: include_str!("configs/ruff.toml"),
        file_name: "ruff.toml",
        flag: "--config",
    }),
    setup: &[],
}
```

## Selection

1. repoctl compiles the globs of each tool with the `globset` crate. structlint
   already uses this crate through `ignore`.
2. A `Files` tool is selected when at least one file matches its globs. Its file list
   is the matching files.
3. A `Directory` tool is selected when at least one file matches its markers. It runs
   one time in the directory of each matching marker. For example, Clippy runs in
   each directory that has a `Cargo.toml` with a `[workspace]` table, or a
   `Cargo.toml` that is not part of a workspace.
4. The exception file can remove paths from the file list of one tool. See
   [Exceptions](#exceptions).

`repoctl tools` prints the selected tools, their versions, and the files or markers
that selected each one.

## Running a tool

### Managed tools

repoctl runs a `Managed` tool with this command:

```text
mise x <package>@<version> -- <command> <config flag> <config path> <files>
```

For example:

```text
mise x ruff@0.14.0 -- ruff check --no-fix --config ~/.cache/repoctl/0.1.0/ruff.toml a.py b.py
```

mise installs the tool when it is missing, then runs it. The installed tool stays in
the mise data directory, so later runs do not download it again. A tool that is not
selected never runs, so it never installs.

This was tested on 2026-11-12: `mise x ruff@0.14.0 -- ruff --version` installed
ruff 0.14.0 with no entry in any `mise.toml`, in 1.6 seconds.

repoctl needs `mise` on `PATH`. If it is missing, repoctl stops with exit status 2 and
prints the install command for mise.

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

### Setup paths

Some tools need a step of the project before they can run. For example, tsc needs
`node_modules`, and ty needs the virtual environment `.venv`. repoctl does not run
these steps, because each project owns its own setup.

Before a tool runs, repoctl checks that each `setup` path exists in the working
directory. If a path is missing, repoctl stops with exit status 2 and prints the
`hint` of that path.

### Built-in tools

structlint runs inside repoctl. repoctl passes it the file list from file discovery.
This needs a new structlint library function that takes a file list, in place of the
paths to walk.

### Process details

- **Working directory:** the repository root for `Files` tools, and the marker
  directory for `Directory` tools.
- **File arguments:** paths are relative to the working directory. repoctl splits a
  long list into batches, so that each command line stays below the limit of the
  platform. The Windows limit is 32,767 characters, and it is the smallest.
- **Parallel runs:** `check` runs the selected tools at the same time, at most one for
  each CPU core. Each tool gets its own pipes for stdout and stderr.
- **Color:** the output goes to a pipe, not a terminal. Most tools then print no
  color codes, and agents get plain text.
- **Environment:** each tool inherits the environment of repoctl.

## Settings

repoctl owns the settings of each tool. A project cannot weaken them.

1. **Config files.** The `configs/` directory of the crate has one file for each tool
   that has a config file. `include_str!` embeds each file in the binary. Before a run,
   repoctl writes each needed file to `<user cache>/repoctl/<repoctl version>/`. It
   passes the path with the flag of the tool, such as `ruff --config <path>`.
2. **Project config files are ignored.** A tool that gets an explicit config path does
   not read the config files of the project. This was tested with ruff 0.14.0: with
   `--config <path>`, ruff ignored a root `ruff.toml` and a nested `ruff.toml`.
3. **Flags.** A tool without a config file gets its settings as flags in the `check`
   and `fix` commands of its entry.
4. **Rust lints.** Clippy reads lint levels from the `[lints]` table of the project
   `Cargo.toml`. repoctl adds its lint levels as flags after `--`, such as
   `cargo clippy --workspace --all-targets --locked -- -D clippy::pedantic`. An
   `#[expect(..., reason = "...")]` attribute in the code still applies to one item.
   The interaction with a project `[lints]` table is open decision 6.
5. **Exceptions.** repoctl adds the entries of the exception file to the generated
   config files before it writes them. For example, a word entry goes into the
   `extend-words` table of the typos config.

## Exceptions

The exception file holds the settings that must differ between projects. The
proposed name is `repoctl.toml`, in the repository root.

The file has a fixed schema. repoctl reads it with the `serde` and `toml` crates, and
rejects unknown keys. Each entry must have a `reason` that is not empty.

| Entry kind | Effect | Example from tft-ai |
| --- | --- | --- |
| `words` | Words that typos accepts | `dota`, and Riot IDs such as `DA_HerosEntrance18` |
| `skip` | Paths that one tool does not get | `data/snapshots/` for typos, because it is raw third-party data |
| `licenses` | Extra licenses that cargo-deny accepts | `Unicode-3.0` for `unicode-ident` |
| `rules` | Stricter rules for one tool | Clippy `disallowed-types` for `HashMap`, for replay |

```toml
[[words]]
word = "dota"
reason = "Game name"

[[skip]]
tool = "typos"
path = "data/snapshots/"
reason = "Raw third-party data must stay unchanged"
```

The file cannot turn off a rule for the full project, and it cannot change a
structlint limit. Generated code uses `.gitattributes`. The schema is open decision 2.

Settings that are the same in each project are in repoctl, not in the exception file.
For example, ruff allows `assert` in test files in each project.

## Output

repoctl captures the output of each tool. When all tools finish, it prints the output
of each tool in table order, under a header:

```text
== ruff check (12 files)
<stdout of ruff>
<stderr of ruff>
```

A tool that passes and prints nothing gets no header. After the last tool, repoctl
prints one line for each selected tool:

```text
ruff: failed
structlint: passed
typos: passed
```

repoctl does not parse the output of a tool. It uses only the exit status: 0 is a
pass, and other values are a failure.

Exit status of repoctl:

| Status | Meaning |
| --- | --- |
| 0 | All selected tools passed |
| 1 | At least one tool failed |
| 2 | repoctl could not run: no Git repository, no mise, a toolchain that the project does not pin, a missing setup path, a failed install, or an exception file that is not valid |

## Commands

| Command | Effect |
| --- | --- |
| `repoctl check` | Runs the `check` command of each selected tool. Changes no file |
| `repoctl check --staged` | The same, with the files of the next commit only |
| `repoctl fix` | Runs the `fix` command of each selected tool, then runs `check` |
| `repoctl tools` | Lists the selected tools, their versions, and the reason for each selection |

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
   project changes one version. An agent fixes the new failures in the same pull
   request.
4. A `task deps:update` task in this repository shows the latest version of each
   `Managed` tool with `mise latest <package>`. The table is then updated by hand.

## Git hooks and CI

- **Pre-commit hook:** runs `repoctl check --staged`. The hook manager is open
  decision 7.
- **CI:** runs `mise install`, then `repoctl check`. The same command runs locally and
  in CI.

## Initial tool coverage

This list comes from the tools of tft-ai. Each new tool needs a maturity check before
it is added.

| Files | Tools | Source |
| --- | --- | --- |
| All files | structlint | BuiltIn |
| All files | typos, gitleaks, jscpd | Managed |
| Rust | rustfmt, Clippy | Project |
| Rust | cargo-deny, cargo-machete | Managed |
| Python | ruff, vulture | Managed |
| Python | ty | Managed. `Directory` scope with the marker `pyproject.toml` and the setup path `.venv` |
| TypeScript, JavaScript | oxfmt, oxlint | Managed. Type-aware oxlint is Project |
| TypeScript, JavaScript | tsc, knip | Project, with the setup path `node_modules` |
| Markdown | markdownlint-cli2, lychee | Managed |

Other candidates: shellcheck and shfmt for shell, taplo for TOML, actionlint for
GitHub workflows, and a YAML linter.

## Plan

1. Add the `repoctl` crate with file discovery, selection, `check`, the report, and
   structlint as a built-in tool.
2. Add ruff as the first `Managed` tool.
3. Add `fix` and `--staged`.
4. Add the exception file.
5. Add the tools of each language, one language in each pull request. Start from the
   settings in tft-ai.
6. Add the release workflow and publish the first release.
7. Move tft-ai and poe-ai to repoctl, one repository at a time.

## Risks

1. **Private repository.** The mise `github` backend needs a token to download a
   release from a private repository. Each machine and CI job then needs
   `GITHUB_TOKEN`.
2. **First run.** The first run in a new environment installs each selected tool, and
   takes longer.
3. **Tool behavior.** Some tools can read project config files even with an explicit
   config path. Each new tool needs a test for this, as ruff has.

## Open decisions

1. **Scope.** Lint and format only, or also dependency audit, duplicate code, and
   secret scanning? The recommendation is lint and format first, then the others as
   tools in the same table.
2. **Exception file.** The name, the format, and the allowed entries. The
   recommendation is the schema in [Exceptions](#exceptions).
3. **structlint name.** Keep `structlint` as the crate name, or rename it. The
   recommendation is to keep it: it is one tool of many, and `repoctl` is the name of
   the runner.
4. **`file-length` counts code lines.** With this change, deleting a comment or a
   blank line does not make a file shorter. This removes the incentive to trim a file
   in place of splitting it. This is the recommended change.
5. **Review rule for splits.** A reviewer agent flags a diff that deletes comments or
   tests from a file near a limit. This rule belongs in each project's agent
   instructions, not in repoctl.
6. **Project lint tables.** Should repoctl fail when a project `Cargo.toml` allows a
   lint that repoctl denies?
7. **Pre-commit hook.** A `repoctl hook install` command, or a separate hook manager
   such as lefthook.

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
- **Shared config files that each project copies:** copies drift. tft-ai has two
  different copies of its Clippy lint table.
