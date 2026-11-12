# repoctl design

This document describes the proposed design of repoctl. Items in
[Open decisions](#open-decisions) need a decision from the owner before the
implementation starts.

## Purpose

repoctl is one toolchain for all personal projects of the owner. It runs the same lint
and format checks, with the same settings, in each repository and for each language.

Agents write most of the code in these projects. An agent fixes each failed check.
Thus the rules can be strict. The goal is clean code, not a low number of failures.

## Requirements

1. **One pin per project.** A project pins only the repoctl version. repoctl pins the
   version and the settings of each tool that it runs.
2. **Install only what a project needs.** A repository with no Python files does not
   download a Python tool.
3. **Detect the languages.** repoctl finds the languages from the files in the
   repository. The project does not list them.
4. **Fixed rules.** The settings are the same in each project. A project can add a
   small number of exceptions, and each exception has a reason.
5. **Native output.** Each tool prints its own output, unchanged. repoctl adds a
   header line before each tool and a summary at the end.
6. **Two commands.** `repoctl fix` applies all formatters and automatic fixes.
   `repoctl check` reports what remains and changes no file.
7. **All languages.** The design must let a new language be added with no change to
   the runner logic.

## Current state

The repository is a Cargo workspace with one crate.

| Crate | Purpose | State |
| --- | --- | --- |
| [`structlint`](../crates/structlint/README.md) | Structure limits for Rust, Python, JavaScript, and TypeScript | Works |
| `repoctl` | The runner that this document describes | Not started |

structlint came from `tools/structlint` of the tft-ai repository, with its history.

### structlint rules

| Rule | Limit |
| --- | --- |
| `file-length` | 500 lines per file |
| `directory-size` | 15 entries per directory |
| `comment-block` | 3 lines per block of normal comments |
| `doc-comment-block` | 10 lines per block of doc comments |
| `comment-width` | 100 characters per line that contains a comment |
| `function-length` | 100 code lines per function |
| `cognitive-complexity` | 15 per function |
| `parse-error` | Files must parse |

The limits are fixed. There is no configuration file, and no result can be
suppressed.

### Changes after the import

| Commit | Change |
| --- | --- |
| `a01e525` | The repository is a Cargo workspace. The lints are workspace lints |
| `545aabb` | Each violated rule prints one `help:` line with the expected fix |
| `c12c2af` | `comment-width` exempts a line that ends with a URL |
| `e80c516` | Files with `linguist-generated` or `linguist-vendored` in `.gitattributes` are skipped |
| `eebc191` | A Rust let chain counts as one run of `&&` |
| `75d076d` | `.js`, `.mjs`, `.cjs`, and `.jsx` files are checked |
| `fd13f44` | A TypeScript `/** */` comment is a doc comment only before a declaration. A `describe` callback is not a function |
| `db389c6` | The help text asks for a file name that describes the content |

## Findings from the rule review

The review used the tft-ai repository on 2026-11-11: 494 source files and 86,892
lines. structlint reported 0 problems.

### The limits bind

| Measure | Result |
| --- | --- |
| Files of 450 to 499 lines (limit 500) | 29 of 494. 18 of them are tests |
| Files of 490 to 499 lines | 11 |
| Directories with exactly 15 entries (limit 15) | 9 of 96 |

Files grow until they reach a limit, and then an agent splits them. This is the
expected behavior.

### Risk: trimming in place of splitting

An agent can get below a limit with an edit that does not improve the structure:

| Method | Blocked now |
| --- | --- |
| Join lines | Yes. The formatters split them again |
| Delete blank lines | Mostly. The formatters keep some blank lines |
| Delete comments or doc comments | No |
| Delete or merge tests | No |
| Split a file into names such as `part_2.rs` | No |

The history of three files near the limit showed growth through feature commits and
no trimming. Thus this is a risk, not a confirmed problem. The full history was not
checked.

The current mitigation is text: the `help:` lines of `file-length` and
`directory-size` forbid trimming and names that only show the split. Two more
mitigations are open: see [Open decisions](#open-decisions) items 4 and 5.

### Doc comment limit stays at 10 lines

A limit of 3 lines for doc comments conflicts with other rules:

- Clippy `pedantic` requires an `# Errors` section in the doc comment of a public
  function that returns `Result`, and a `# Panics` section when it can panic. The
  shortest valid block with one section has 5 lines.
- A Python multi-line docstring has at least 4 lines.

In tft-ai, 4,529 Rust doc blocks have 1 to 3 lines, and 197 have 4 to 10 lines. 111
of the 197 contain `# Errors` or `# Panics`.

### Known gaps in structlint

1. Code inside Rust macro calls is not measured, because the grammar does not parse
   it.
2. The `describe` detection uses names. Mocha `context` is not detected.
3. The `.gitattributes` skip can be misused: an agent can mark a written file as
   generated. The README forbids this, but structlint cannot detect it.

## Prior art

| Tool | Detection | Install | Shared settings |
| --- | --- | --- | --- |
| Trunk | `trunk init` scans files and writes `trunk.yaml`. A linter can turn on when its files exist | Pinned versions in an isolated cache | A public plugin repository, pinned by tag or SHA |
| qlty | `qlty init` turns on plugins from the languages and config files that it finds | Each plugin declares a runtime and a package | No mechanism found |
| MegaLinter | Runs the linters whose files exist | Docker images. A flavor holds one language set | Not covered |
| hk | Each step has a file glob. A step with no match is skipped | None. It runs tools from the environment, usually through mise | A Pkl package with `amends` |
| prek | File patterns of each hook | Installs toolchains when they are needed | Not covered |

The common pattern is: detect at setup, write a pinned list in the project, and
install that list. repoctl differs in two ways. It detects at each run, so the
project keeps no list. It installs each tool only when the tool runs.

Sources:

- [Trunk CLI](https://docs.trunk.io/references/cli/getting-started)
- [Trunk plugins](https://docs.trunk.io/references/cli/configuration/plugins)
- [qlty plugins](https://docs.qlty.sh/cli/concepts/plugins)
- [MegaLinter](https://github.com/oxsecurity/megalinter)
- [hk configuration](https://hk.jdx.dev/configuration.html)
- [prek](https://prek.j178.dev/)
- [mise troubleshooting](https://mise.jdx.dev/troubleshooting.html)

## Proposed design

### Overview

```mermaid
flowchart TD
  A[repoctl check or fix] --> B[List tracked files]
  B --> C{Files match<br/>the tool globs?}
  C -- no --> D[Skip the tool]
  C -- yes --> E[mise x tool@version<br/>installs on first use]
  E --> F[Run with fixed flags]
  B --> G[structlint<br/>in process]
  F --> H[Native output<br/>under a header]
  G --> H
  H --> I[Summary of<br/>each tool]
```

### Tool table

The runner has one table of tools in its code, as structlint has one syntax table per
language. Each entry has:

| Field | Content |
| --- | --- |
| `name` | The tool name in the output, such as `ruff` |
| `source` | `Managed` (repoctl installs it) or `Project` (the project supplies it) |
| `package` | The mise tool and pinned version, for a `Managed` tool |
| `globs` | The files that the tool checks |
| `check` | The command that reports problems and changes no file |
| `fix` | The command that changes files, or none |

A new tool is one new entry. The runner logic does not change.

### Detection

1. repoctl lists the files with `git ls-files`. It also lists untracked files that Git
   does not ignore.
2. It removes files that `.gitattributes` marks as generated or vendored, with the same
   logic as structlint.
3. It selects each tool that has at least one matching file.
4. It passes only the matching files to the tool, when the tool accepts a file list.

### Install

A `Managed` tool runs through `mise x <package>@<version> -- <command>`. mise installs
the tool the first time, and then reuses the cached copy. A tool that is not selected
is never installed.

A `Project` tool needs the toolchain or the dependencies of the project. repoctl does
not install it. repoctl sets its flags and runs it. Examples:

| Tool | Reason |
| --- | --- |
| Clippy, rustfmt | Must match the Rust version of the project |
| ty, pyright | Need the Python environment of the project |
| tsc, knip, type-aware oxlint | Need the installed packages of the project |

When a `Project` tool is missing, repoctl reports an error with the install command.
It does not skip the tool.

### Settings

repoctl passes all settings on the command line or through a config file that it
writes to its cache directory. Where a tool supports it, repoctl also turns off the
search for project config files, so a project file cannot weaken a rule. For example:
`ruff check --isolated --config <file>`.

Some tools read settings only from project files. Clippy reads the `[lints]` table of
`Cargo.toml`. For these tools, repoctl passes the lints as flags, such as
`cargo clippy -- -D clippy::pedantic`. A project `[lints]` table can still allow a
lint. See [Open decisions](#open-decisions) item 6.

### Output

repoctl prints the output of each tool unchanged, under a header line:

```text
== ruff check (12 files)
<the output of ruff>
```

After the last tool, repoctl prints the result of each selected tool, from its exit
status:

```text
ruff: failed
structlint: passed
typos: passed
```

repoctl does not parse the output of a tool. The reasons:

1. Agents know the native formats of common tools well.
2. Native output has more context than one line, such as the code, the suggested
   change, and a link to the rule documentation.
3. A parser breaks when a tool upgrade changes its output. With no parsers, there is
   no such maintenance.

structlint keeps its `help:` lines. The other tools have their own fix hints.

Exit status: 0 when all tools pass, 1 when a tool fails, and 2 on an error of repoctl
itself, such as a tool that cannot install.

### Commands

| Command | Effect |
| --- | --- |
| `repoctl check` | Runs each `check` command. Changes no file |
| `repoctl fix` | Runs each `fix` command, one tool at a time, then runs `check` |
| `repoctl tools` | Lists the selected tools, their versions, and the reason for each selection |

`fix` runs the tools in a fixed order, because two formatters can change the same
file.

### Project exceptions

Some settings must differ per project, such as the `typos` word list. A small file in
the project holds them. Each entry has a required reason. The structlint limits have
no exceptions. The file format is open: see [Open decisions](#open-decisions) item 2.

### Distribution and upgrades

1. Each repoctl release publishes prebuilt binaries in GitHub releases.
2. A project pins repoctl in its `mise.toml`, for example
   `"github:myang3577/repoctl" = "0.1.0"`.
3. A release changes the tool versions and the settings together. To upgrade, a
   project changes one version. An agent fixes the new failures in the same pull
   request.

### Git hooks and CI

- **Pre-commit hook:** runs `repoctl check` on the staged files.
- **CI:** runs `repoctl check` on all files. The same command runs locally and in CI.

## Implementation plan

1. Add the `repoctl` crate: the tool table, detection, and `check` with structlint in
   process, the headers, and the summary.
2. Add one `Managed` tool, ruff, through `mise x`. This step verifies the install path.
3. Add `fix`.
4. Add the project exception file.
5. Add the tools of each language, one language in each pull request. Start from the
   settings in tft-ai.
6. Publish the first release. Then move tft-ai and poe-ai to repoctl, one repository
   at a time.

## Initial tool coverage

This list is a proposal. Each entry needs a maturity check before it is added.

| Files | Tools in tft-ai now | Source |
| --- | --- | --- |
| Rust | rustfmt, Clippy, cargo-deny, cargo-machete | Project, Project, Managed, Managed |
| Python | ruff, ty, vulture | Managed, Project, Managed |
| TypeScript, JavaScript | oxfmt, oxlint, tsc, knip | Managed or Project, Project, Project, Project |
| Markdown | markdownlint-cli2, lychee | Managed |
| All files | structlint, typos, jscpd, gitleaks | Built in, Managed, Managed, Managed |

Other candidates: shellcheck and shfmt for shell, taplo for TOML, actionlint for
GitHub workflows, and a YAML linter.

## Risks

These facts are not verified. The implementation plan tests each of them early.

1. `mise x <tool>@<version>` installs a tool that is not in a `mise.toml`.
2. mise can install repoctl from a private GitHub repository. The `github` backend
   needs a token for a private repository.
3. The first run in a new environment can be slow, because each tool installs then.

## Open decisions

1. **Scope.** Lint and format only, or also dependency audit, duplicate code, and
   secret scanning? The recommendation is lint and format first, then the others as
   tools in the same table.
2. **Exception file.** The name, the format, and the allowed entries. The
   recommendation is a TOML file with a fixed schema and a required `reason` for each
   entry.
3. **structlint name.** Keep `structlint` as the crate name, or rename it. The
   recommendation is to keep it: it is one tool of many, and `repoctl` is the name of
   the runner.
4. **`file-length` counts code lines.** With this change, deleting a comment or a
   blank line does not make a file shorter. This removes the incentive to trim. The
   comment rules still limit comments. This is the recommended change.
5. **Review rule for splits.** A reviewer agent flags a diff that deletes comments or
   tests from a file near a limit. This rule belongs in each project's agent
   instructions, not in repoctl.
6. **Project lint tables.** Should repoctl fail when a project `Cargo.toml` allows a
   lint that repoctl denies?
7. **Pre-commit hook.** A `repoctl hook install` command, or a separate hook manager
   such as lefthook.

## Appendix: Rejected decisions

- **hk as the runner:** hk needs Pkl as an extra configuration language in each
  project. It also leaves the install of each tool to the project, and repoctl
  installs each tool through `mise x` only when the tool runs.
- **One output format for all tools:** it needs a parser for each tool, and a tool
  upgrade can break the parser. The native output also has more context for agents.
- **Trunk:** a company controls it, each repository needs a `trunk.yaml`, and its
  shared plugin repositories must be public.
- **MegaLinter:** each run starts a Docker container of several gigabytes. This is too
  slow for a pre-commit hook.
- **A doc comment limit of 3 lines:** it conflicts with the Clippy `# Errors` and
  `# Panics` sections and with Python multi-line docstrings.
- **Cohesion metrics such as LCOM:** they are complex and give many false results on
  Rust modules and test files.
- **Shared config files that each project copies:** copies drift. tft-ai has two
  different copies of its Clippy lint table.
