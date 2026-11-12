# Runner details

This document gives the details of the runner that [the design](../design.md)
describes.

## Tool table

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

## Detection

1. repoctl lists the files with `git ls-files`. It also lists untracked files that Git
   does not ignore.
2. It removes files that `.gitattributes` marks as generated or vendored, with the same
   logic as structlint.
3. It selects each tool that has at least one matching file.
4. It passes only the matching files to the tool, when the tool accepts a file list.

## Install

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

## Settings

repoctl passes all settings on the command line or through a config file that it
writes to its cache directory. Where a tool supports it, repoctl also turns off the
search for project config files, so a project file cannot weaken a rule. For example:
`ruff check --isolated --config <file>`.

Some tools read settings only from project files. Clippy reads the `[lints]` table of
`Cargo.toml`. For these tools, repoctl passes the lints as flags, such as
`cargo clippy -- -D clippy::pedantic`. A project `[lints]` table can still allow a
lint. See [Open decisions](../design.md#open-decisions) item 6.

## Output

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

## Commands

| Command | Effect |
| --- | --- |
| `repoctl check` | Runs each `check` command. Changes no file |
| `repoctl fix` | Runs each `fix` command, one tool at a time, then runs `check` |
| `repoctl tools` | Lists the selected tools, their versions, and the reason for each selection |

`fix` runs the tools in a fixed order, because two formatters can change the same
file.

## Distribution and upgrades

1. Each repoctl release publishes prebuilt binaries in GitHub releases.
2. A project pins repoctl in its `mise.toml`, for example
   `"github:myang3577/repoctl" = "0.1.0"`.
3. A release changes the tool versions and the settings together. To upgrade, a
   project changes one version. An agent fixes the new failures in the same pull
   request.

## Git hooks and CI

- **Pre-commit hook:** runs `repoctl check` on the staged files.
- **CI:** runs `repoctl check` on all files. The same command runs locally and in CI.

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
