# repoctl design

repoctl is one toolchain for all personal projects of the owner. It runs the same lint
and format checks, with the same settings, in each repository and for each language.

Agents write most of the code in these projects, and an agent fixes each failed check.
Thus the rules can be strict. The goal is clean code, not a low number of failures.

Related documents:

| Document | Content |
| --- | --- |
| [Runner details](details/runner.md) | The tool table, detection, install, settings, output, and risks |
| [structlint rule review](research/rule-review.md) | Findings about the structlint limits in a real repository |
| [Prior art](research/prior-art.md) | How other tools detect languages and install tools |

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
7. **All languages.** A new language or tool does not change the runner logic.

## Design

```mermaid
flowchart TD
  A[repoctl check or fix] --> B[List the files]
  B --> C{Files match<br/>the tool?}
  C -- no --> D[Skip the tool]
  C -- yes --> E[Install on<br/>first use]
  E --> F[Run with<br/>fixed settings]
  F --> G[Native output<br/>and a summary]
```

1. **Tool table.** The runner has one table of tools in its code. Each entry has the
   files that the tool checks, its pinned version, and its check and fix commands.
2. **Detection.** repoctl lists the files of the repository and selects each tool that
   has matching files. Generated and vendored files are not included.
3. **Install.** repoctl installs a selected tool through mise the first time that the
   tool runs. A tool that is not selected is never installed.
4. **Project tools.** Some tools need the toolchain or the dependencies of the project,
   such as Clippy and tsc. repoctl sets their settings, and the project installs them.
5. **Settings.** repoctl gives each tool its settings directly. A project config file
   cannot weaken a rule.
6. **Output.** repoctl prints the output of each tool under a header, then the result
   of each tool.
7. **Exceptions.** A small file in the project holds the settings that must differ, such
   as words for the spell checker. Each entry has a reason.
8. **Distribution.** Each release publishes prebuilt binaries. A project pins one
   repoctl version in its `mise.toml`. A new release changes all tool versions and
   settings together.

## Components

| Crate | Purpose | State |
| --- | --- | --- |
| [`structlint`](../crates/structlint/README.md) | Structure limits for Rust, Python, JavaScript, and TypeScript | Works |
| `repoctl` | The runner | Not started |

repoctl runs structlint in process, as one tool of the table.

## Plan

1. Add the `repoctl` crate with detection and `check`, and structlint as the first tool.
2. Add the first installed tool, ruff, to verify the install path.
3. Add `fix`.
4. Add the project exception file.
5. Add the tools of each language, one language at a time.
6. Publish the first release. Then move tft-ai and poe-ai to repoctl, one at a time.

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
   blank line does not make a file shorter. This removes the incentive to trim a file
   in place of splitting it. This is the recommended change.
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
  installs each tool only when the tool runs.
- **Trunk:** a company controls it, each repository needs a `trunk.yaml`, and its
  shared plugin repositories must be public.
- **MegaLinter:** each run starts a Docker container of several gigabytes. This is too
  slow for a pre-commit hook.
- **One output format for all tools:** it needs a parser for each tool, and a tool
  upgrade can break the parser. The native output also has more context for agents.
- **A doc comment limit of 3 lines:** it conflicts with the Clippy `# Errors` and
  `# Panics` sections and with Python multi-line docstrings.
- **Cohesion metrics such as LCOM:** they are complex and give many false results on
  Rust modules and test files.
- **Shared config files that each project copies:** copies drift. tft-ai has two
  different copies of its Clippy lint table.
