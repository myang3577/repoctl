# repoctl

One command for all checks of a repository: formatters, linters, type checkers, dead
code, dependencies, secrets, and structure. repoctl finds the languages of the files,
selects the tools, installs them at pinned versions, and runs them with one shared set
of strict settings.

To add repoctl to an existing repository with an agent, paste this text into the agent:

```text
Onboard this repository to repoctl. Read and follow
https://github.com/myang3577/repoctl/blob/main/docs/onboarding.md.
Work through all steps without waiting for me. When the guide says to
ask the owner, record the item with file:line and the reason, continue
with the other work, and give me all open items together before PR 4.
```

```mermaid
flowchart TD
    A[Git files] --> B[Select tools by language]
    B --> C[Write generated configs]
    C --> D[Run each tool]
    D --> E[One report and exit status]
```

## Commands

| Command                  | Effect                                                                |
| ------------------------ | --------------------------------------------------------------------- |
| `repoctl check`          | Run all selected checks. Changes no file                              |
| `repoctl check --staged` | The same, for the files of the next commit only                       |
| `repoctl fix`            | Write the generated configs, run the safe fixes, then run `check`     |
| `repoctl tools`          | Show the selected tools, their versions, and why each one is selected |
| `repoctl tools --all`    | Show all tools and their pinned versions                              |
| `repoctl hook install`   | Install a pre-commit hook that runs `repoctl check --staged`          |

Exit status: 0 if all tools pass, 1 if a tool fails or a generated config is not up to
date, 2 if repoctl cannot run.

## Languages and tools

| Language                  | Format      | Lint                | Type check  | Dead code               | Unused dependencies | Dependency audit | Structure  |
| ------------------------- | ----------- | ------------------- | ----------- | ----------------------- | ------------------- | ---------------- | ---------- |
| Rust                      | rustfmt     | Clippy              | Clippy      | Clippy                  | cargo-machete       | cargo-deny       | structlint |
| TypeScript and JavaScript | oxfmt       | oxlint (type-aware) | tsc         | knip                    | knip                | osv-scanner      | structlint |
| Python                    | ruff format | ruff                | ty          | vulture                 | deptry              | osv-scanner      | structlint |
| Go                        | gofmt       | golangci-lint       | go vet      | golangci-lint, deadcode | go mod tidy         | osv-scanner      | structlint |
| Markdown                  | oxfmt       | markdownlint-cli2   | -           | -                       | -                   | -                | -          |
| CSS                       | biome       | biome               | -           | -                       | -                   | -                | -          |
| JSON                      | oxfmt       | biome               | not covered | -                       | -                   | -                | -          |
| YAML                      | oxfmt       | yamllint            | not covered | -                       | -                   | -                | -          |
| GitHub Actions            | oxfmt       | actionlint, zizmor  | actionlint  | -                       | -                   | not covered      | -          |
| TOML                      | oxfmt       | tombi               | tombi       | -                       | -                   | -                | -          |
| HTML                      | oxfmt       | html-validate       | -           | -                       | -                   | -                | -          |

GitHub Actions are the workflow files in `.github/workflows/`, which are also YAML. tombi
checks each TOML file against its schema, such as the schema of `Cargo.toml`. "Not covered"
means that the check applies but has no tool yet: no widely used tool finds the schema of a
JSON or YAML file with pinned schema versions, and zizmor runs offline, so it does not look
up known vulnerable actions. The lock files `package-lock.json`, `npm-shrinkwrap.json`, and
`pnpm-lock.yaml` are not formatted or linted. osv-scanner reads them (along with `uv.lock`,
`bun.lock`, and `go.mod`).

For Rust, cargo-deny also checks licenses, banned crates, and crate sources. The oxlint
config includes the `react`, `jsx-a11y`, and `react-perf` plugins.

Cross-language tools:

| Tool     | Check          | Scope                                  |
| -------- | -------------- | -------------------------------------- |
| typos    | Spelling       | All files                              |
| gitleaks | Secrets        | Git staged, unstaged, and branch diff  |
| jscpd    | Duplicate code | Source files (Rust, TS/JS, Python, Go) |
| lychee   | Links          | Markdown files                         |

[structlint](crates/structlint/README.md) is built into repoctl. Its limits are fixed:
500 code lines per file, 100 code lines per function, cognitive complexity 15, and 15
entries per directory. It also limits the length and the width of comment blocks.

The project toolchain supplies rustfmt, Clippy, tsc, knip, deptry (via `uv`), gofmt,
go vet, and go mod tidy, and the project pins them in `mise.toml`. repoctl installs the
other tools with mise. To see the versions, run `repoctl tools --all`.

## Install

repoctl is in a private repository. Set `GITHUB_TOKEN` to a token with read access to
its contents and attestations. Do not commit the token.

Pin an exact release in the `mise.toml` of the project:

```toml
[tools]
"github:myang3577/repoctl" = "0.0.8"
```

Install the project dependencies first, because tsc and knip need `node_modules`, and ty
and deptry need `.venv` and `uv.lock`. Then run:

```sh
mise install
repoctl fix
repoctl hook install
```

Commit the generated config files. `repoctl check` fails when one of them is missing or
changed.

Use an exact pin, not `latest`. With `latest`, mise keeps any release that is installed,
so two machines can run different releases. Then `repoctl fix` on one machine undoes the
generated configs of the other. To upgrade, change the pin, run `repoctl fix`, and commit
the result.

To add repoctl to an existing repository, follow the
[onboarding guide](docs/onboarding.md).

## Exceptions

The settings are strict and the same for all projects. A project can add a
`repoctl.toml` in its root. Each entry needs a `reason`:

- `[[skip]]` removes a path from one tool.
- `[[allow]]` turns one rule off for listed paths, for oxlint, or for one package, for deptry.
- `[[rules]]` adds a stricter setting, such as an import boundary for a set of paths.
- `[[words]]` adds a word that typos accepts.
- `[[licenses]]` adds a license that cargo-deny accepts.

`repoctl.toml` cannot turn off a rule for the whole project. For the keys and examples, see
[the repoctl crate README](crates/repoctl/README.md#exceptions).

## More information

- [docs/onboarding.md](docs/onboarding.md): add repoctl to an existing repository.
- [crates/repoctl/README.md](crates/repoctl/README.md): the details of each command,
  tool, and exception.
- [crates/structlint/README.md](crates/structlint/README.md): the structure rules.
- [docs/development.md](docs/development.md): work on repoctl, the shared rule policy,
  and releases.
- [docs/design.md](docs/design.md): the design.
