# structlint

An opinionated structure linter for Rust, Python, and TypeScript source files.

The limits are fixed. There is no configuration file, there are no options, and
results cannot be suppressed. Fix the code.

## Rules

| Rule | Limit |
| --- | --- |
| `file-length` | 500 lines per file |
| `directory-size` | 15 entries per directory |
| `comment-block` | 3 lines per block of normal comments |
| `doc-comment-block` | 10 lines per block of doc comments |
| `comment-width` | 100 characters per line that contains a comment |
| `function-length` | 100 code lines per function |
| `cognitive-complexity` | 15 per function |
| `parse-error` | Files must parse. Other checks do not run on a file that does not parse |

Definitions:

- **Directory entry:** a source file, or a subdirectory that contains source files.
  Other files, such as snapshots, data, and lockfiles, are not counted.
- **Comment block:** comments on adjacent lines. A blank line or a code-only line
  ends the block. Trailing comments count.
- **Doc comment:** Rust `///`, `//!`, `/** */`, and `/*! */`; TypeScript `/** */`;
  and Python docstrings of modules, classes, and functions.
- **Code line:** a line with a character outside comments and docstrings.
- **Function:** an outermost function or method. Nested functions and closures are
  measured as part of the function that contains them.
- **Cognitive complexity:** the definition in G. Ann Campbell's white paper
  [Cognitive Complexity](https://www.sonarsource.com/docs/CognitiveComplexity.pdf).
  Recursion is not counted, because a call cannot be resolved from syntax alone.
  Rust `let ... else` counts as an `else`, and a Python comprehension `if` adds 1.

Files and extensions:

| Language | Extensions |
| --- | --- |
| Rust | `.rs` |
| Python | `.py`, `.pyi` |
| TypeScript | `.ts`, `.mts`, `.cts`, `.tsx` |

structlint skips files that Git ignores, and hidden files and directories. It reads
`.gitignore` files also outside a Git repository.

## Usage

```sh
structlint [PATH]...
```

The default `PATH` is the current directory. Each problem prints as
`path:line: rule: message`. Exit status is 0 if there are no problems, 1 if there are
problems, and 2 on an error.

## Development

Install the tools with `mise install`, then run all checks:

```sh
task check
```

`task check` runs:

1. `cargo fmt --check`.
2. Clippy with all warnings as errors. The lints are in `Cargo.toml`.
3. `cargo deny check` for advisories, licenses, duplicate versions, and sources, with
   the settings in `deny.toml`. Then `cargo machete` for unused dependencies.
4. The tests through `cargo llvm-cov`. The task fails below 95% line coverage.
5. structlint on its own source.

To update the tools in `mise.toml` and the crates in `Cargo.toml` and `Cargo.lock` to
their latest versions, major versions included, run:

```sh
task deps:update
```

Update the action versions in `.github/workflows/structlint.yml` by hand. Find each
latest release with `gh api repos/<owner>/<repo>/releases/latest --jq .tag_name`.

## Add a language

1. Add the tree-sitter grammar crate to `Cargo.toml`.
2. Add a syntax table in `src/lang/`. It maps the grammar's node kinds to functions,
   branches, comments, and the other groups of `Syntax`.
3. Add a `Language` variant and its file extensions in `src/lang/mod.rs`.
4. Add complexity and comment tests for the language in `tests/checks/`.

## Independence

This directory does not depend on the rest of the repository, and the rest of the
repository uses it only as a binary. It has its own Cargo workspace, lockfile, tool
versions (`mise.toml`, Rust included), Taskfile, and CI workflow
(`.github/workflows/structlint.yml`). To move it to its own repository, keep its
commits limited to this directory and the workflow, then run
`git filter-repo --subdirectory-filter tools/structlint` on a clone.
