# structlint rule review

This document records the review of the structlint rules. The design decisions that
come from it are in [the design](../design.md). The rules and their limits are in
[the structlint README](../../crates/structlint/README.md).

The review used the tft-ai repository on 2026-11-11: 494 source files and 86,892
lines. structlint reported 0 problems.

## The limits bind

| Measure                                        | Result                          |
| ---------------------------------------------- | ------------------------------- |
| Files of 450 to 499 lines (limit 500)          | 29 of 494. 18 of them are tests |
| Files of 490 to 499 lines                      | 11                              |
| Directories with exactly 15 entries (limit 15) | 9 of 96                         |

Files grow until they reach a limit, and then an agent splits them. This is the
expected behavior.

## Risk: trimming in place of splitting

An agent can get below a limit with an edit that does not improve the structure:

| Method                                      | Blocked now                                  |
| ------------------------------------------- | -------------------------------------------- |
| Join lines                                  | Yes. The formatters split them again         |
| Delete blank lines                          | Mostly. The formatters keep some blank lines |
| Delete comments or doc comments             | No                                           |
| Delete or merge tests                       | No                                           |
| Split a file into names such as `part_2.rs` | No                                           |

The history of three files near the limit showed growth through feature commits and
no trimming. Thus this is a risk, not a confirmed problem. The full history was not
checked.

The current mitigation is text: the `help:` lines of `file-length` and
`directory-size` forbid trimming and names that only show the split. The design also
makes `file-length` count code lines only. See [Plan](../design.md#plan) step 1.

## Doc comment limit stays at 10 lines

A limit of 3 lines for doc comments conflicts with other rules:

- Clippy `pedantic` requires an `# Errors` section in the doc comment of a public
  function that returns `Result`, and a `# Panics` section when it can panic. The
  shortest valid block with one section has 5 lines.
- A Python multi-line docstring has at least 4 lines.

In tft-ai, 4,529 Rust doc blocks have 1 to 3 lines, and 197 have 4 to 10 lines. 111
of the 197 contain `# Errors` or `# Panics`.

## Known gaps in structlint

1. Code inside Rust macro calls is not measured, because the grammar does not parse
   it.
2. The `describe` detection uses names. Mocha `context` is not detected.
3. The `.gitattributes` skip can be misused: an agent can mark a written file as
   generated. The README forbids this, but structlint cannot detect it.

## Changes from this review

| Commit    | Change                                                                                                            |
| --------- | ----------------------------------------------------------------------------------------------------------------- |
| `a01e525` | The repository is a Cargo workspace. The lints are workspace lints                                                |
| `545aabb` | Each violated rule prints one `help:` line with the expected fix                                                  |
| `c12c2af` | `comment-width` exempts a line that ends with a URL                                                               |
| `e80c516` | Files with `linguist-generated` or `linguist-vendored` in `.gitattributes` are skipped                            |
| `eebc191` | A Rust let chain counts as one run of `&&`                                                                        |
| `75d076d` | `.js`, `.mjs`, `.cjs`, and `.jsx` files are checked                                                               |
| `fd13f44` | A TypeScript `/** */` comment is a doc comment only before a declaration. A `describe` callback is not a function |
| `db389c6` | The help text asks for a file name that describes the content                                                     |
