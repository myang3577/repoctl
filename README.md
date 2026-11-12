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
generated config files. Commit them. In this repository, run
`cargo run --locked -p repoctl -- fix`. osv-scanner needs the network.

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
