# repoctl

One toolchain for all personal projects: the same checks, with the same settings, in
each repository and for each language.

## Status

The repository contains one tool. The runner is not written yet. See the
[design](docs/design.md).

| Crate | Purpose | State |
| --- | --- | --- |
| [`structlint`](crates/structlint/README.md) | Structure limits for Rust, Python, JavaScript, and TypeScript source files | Works |
| `repoctl` | Runner that detects the languages of a repository and runs each check | Planned |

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
5. structlint on the source of this repository.

To update the tools in `mise.toml` and the crates in each `Cargo.toml` and in
`Cargo.lock` to their latest versions, major versions included, run:

```sh
task deps:update
```

Update the action versions in `.github/workflows/ci.yml` by hand. Find each latest
release with `gh api repos/<owner>/<repo>/releases/latest --jq .tag_name`.
