# repoctl

One toolchain for all personal projects: the same checks, with the same settings, in
each repository and for each language.

## Status

The runner works for structlint and ruff. The other tools in the [design](docs/design.md)
are not added yet.

| Crate | Purpose | State |
| --- | --- | --- |
| [`structlint`](crates/structlint/README.md) | Structure limits for Rust, Python, JavaScript, and TypeScript source files | Works |
| [`repoctl`](crates/repoctl/README.md) | Runner that detects the languages of a repository and runs each check | Works for structlint and ruff. Other tools, `--staged`, hooks, and the exception file are planned |

## Development

Install the tools with `mise install`, then run all checks:

```sh
task check
```

`task check` runs:

1. `cargo fmt --check`.
2. Clippy with all warnings as errors. The lints are in the root `Cargo.toml`.
3. `cargo deny check` for advisories, licenses, duplicate versions, and sources, with
   the settings in `deny.toml`. Then `cargo machete` for unused dependencies.
4. The tests through `cargo llvm-cov`. The task fails below 95% line coverage.
5. `repoctl check` on this repository. It runs structlint on the source.

To update the tools in `mise.toml` and the crates in each `Cargo.toml` and in
`Cargo.lock` to their latest versions, major versions included, run:

```sh
task deps:update
```

The task also shows the pinned and the latest version of each tool that repoctl
installs. The tool table in `crates/repoctl/src/tools/table.rs` is updated by hand.

Update the action versions in `.github/workflows/ci.yml` by hand. Find each latest
release with `gh api repos/<owner>/<repo>/releases/latest --jq .tag_name`.
