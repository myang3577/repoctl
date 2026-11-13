# repoctl

One toolchain for all personal projects: the same checks, with the same settings, in
each repository and for each language.

## Status

The runner works for structlint, the tools for all files, the Rust tools, the Markdown
tools, the TypeScript and JavaScript tools, the Python tools, and the Go tools.

| Crate                                       | Purpose                                                                        | State                                                                                                                                                                                                 |
| ------------------------------------------- | ------------------------------------------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [`structlint`](crates/structlint/README.md) | Structure limits for Rust, Go, Python, JavaScript, and TypeScript source files | Works                                                                                                                                                                                                 |
| [`repoctl`](crates/repoctl/README.md)       | Runner that detects the languages of a repository and runs each check          | Works for structlint, the tools for all files, and the Rust, Markdown, TypeScript, JavaScript, Python, and Go tools. `--staged`, `hook install`, and the exception file work. Other tools are planned |

## Tools

repoctl selects the tools from the languages of the files in a repository. The tool table
is in `crates/repoctl/src/tools/table/`. The language table is in
`crates/repoctl/src/tools/languages.rs`.

Run `repoctl tools` to see the tools that a repository selects. Run `repoctl tools --all`
to see each tool of the table.

The settings of the tools are in `crates/repoctl/src/tools/configs/`. `repoctl fix` writes
them to the repository as generated config files.

### Tools for each language

"Project" means that the tool comes from the project toolchain, and not from repoctl.
The project pins its version. For deptry, repoctl pins the version in the command.

| Category            | Rust                | TypeScript and JavaScript               | Python                      | Go                                    | Markdown                                           |
| ------------------- | ------------------- | --------------------------------------- | --------------------------- | ------------------------------------- | -------------------------------------------------- |
| Format              | rustfmt (Project)   | oxfmt 0.78.0                            | ruff format 0.17.4          | gofmt (Project)                       | oxfmt 0.78.0                                       |
| Lint                | Clippy (Project)    | oxlint 1.93.0, oxlint-tsgolint 7.0.2006 | ruff 0.17.4                 | golangci-lint 2.15.0                  | markdownlint-cli2 0.24.0                           |
| Type check          | Clippy (Project)    | tsc (Project)                           | ty 0.0.101                  | go-vet (Project)                      | Not applicable: Markdown has no code               |
| Dead code           | Clippy (Project)    | knip (Project)                          | vulture 2.16                | golangci-lint 2.15.0, deadcode 0.52.0 | Not applicable: Markdown has no code               |
| Unused dependencies | cargo-machete 0.9.2 | knip (Project)                          | deptry 0.25.1 (Project, uv) | go-mod-tidy (Project)                 | Not applicable: no dependencies                    |
| Dependency audit    | osv-scanner 2.7.1   | osv-scanner 2.7.1                       | osv-scanner 2.7.1           | osv-scanner 2.7.1                     | Not applicable: no dependencies                    |
| Structure           | structlint          | structlint                              | structlint                  | structlint                            | Not applicable: structlint checks source code only |

cargo-deny 0.20.2 also checks Rust licenses, banned crates, and crate sources.

For Go, the tool is `deadcode`: repoctl fails it when it prints anything, because it exits
with 0 when it finds dead code. It runs `deadcode ./...` in a module with a `main` package,
`deadcode -test ./...` in a module with tests only, and does not run in another module.
osv-scanner reads `go.mod`.

structlint is built into repoctl, so it has no version.

### Tools for all files

| Tool     | Purpose        | Version |
| -------- | -------------- | ------- |
| typos    | Spelling       | 1.52.2  |
| gitleaks | Secrets        | 8.30.1  |
| jscpd    | Duplicate code | 5.4.3   |
| lychee   | Links          | 0.24.2  |

## Development

Install the tools with `mise install`, then run all checks:

```sh
task check
```

`task check` runs:

1. `repoctl check` on this repository. It runs rustfmt, oxfmt, Clippy, cargo-machete,
   cargo-deny, osv-scanner, markdownlint-cli2, structlint, typos, gitleaks, jscpd, and
   lychee. The Go tools run on the fixture module in `crates/repoctl/tests/fixtures/`. The
   lint levels in the root `Cargo.toml` and the settings in the generated config files are
   the settings of repoctl.
2. The tests through `cargo llvm-cov`. The task fails below 95% line coverage.

Run `repoctl fix` to apply the formatters and the automatic fixes, and to write the
generated config files. Formatters run again after the other fixers so lint edits do not
leave formatting drift. Commit the generated files.

Oxlint 1.93.0 has unsafe fixes even under ordinary `--fix`. repoctl omits these six
rules from the automatic fix pass only:

- `vitest/consistent-test-it`: can leave missing test imports.
- `vitest/prefer-called-with`: can change argument-bearing assertions.
- `vitest/prefer-strict-boolean-matchers`: can change numeric truthiness assertions.
- `vitest/prefer-mock-return-shorthand`: can snapshot mutable state and reuse a result.
- `unicorn/prefer-dom-node-dataset`: can break `Element` types and change missing values.
- `unicorn/no-useless-undefined`: can remove required argument positions.

The final check still enforces all six rules and reports findings. Correct them manually
without changing behavior, then run the affected tests and compiler checks. No lint rule
is disabled in check mode. These safeguards do not establish that every other fix is safe.

In this repository, run `cargo run --locked -p repoctl -- fix`. osv-scanner needs the network.

To update the tools in `mise.toml` and the crates in each `Cargo.toml` and in
`Cargo.lock` to their latest versions, major versions included, run:

```sh
task deps:update
```

The task also shows the pinned and the latest version of each tool that repoctl
installs. The tool table in `crates/repoctl/src/tools/table.rs` is updated by hand.

## Release

A push of a tag that starts with `v`, such as `v0.1.0`, starts
`.github/workflows/release.yml`. The workflow creates the GitHub release and uploads one
archive for each target: macOS (arm64 and x86-64), Linux (arm64 and x86-64), and Windows
(x86-64). The archives are `tar.gz` on Unix and `zip` on Windows.

```sh
git tag v0.1.0
git push origin v0.1.0
```

This repository is private. A machine or a CI job that installs repoctl with mise, from
`github:myang3577/repoctl`, needs `GITHUB_TOKEN` in its environment to download the
release.

Update the action versions in `.github/workflows/ci.yml` and
`.github/workflows/release.yml` by hand. Find each latest
release with `gh api repos/<owner>/<repo>/releases/latest --jq .tag_name`.
