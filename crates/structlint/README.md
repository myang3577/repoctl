# structlint

An opinionated structure linter for Rust, Go, Python, JavaScript, and TypeScript
source files.

The limits are fixed. There is no configuration file, there are no options, and
results cannot be suppressed. Fix the code.

## Rules

| Rule                   | Limit                                                                   |
| ---------------------- | ----------------------------------------------------------------------- |
| `file-length`          | 500 code lines per file                                                 |
| `directory-size`       | 15 entries per directory                                                |
| `comment-block`        | 3 lines per block of normal comments                                    |
| `doc-comment-block`    | 10 lines per block of doc comments                                      |
| `comment-width`        | 100 characters per line that contains a comment                         |
| `function-length`      | 100 code lines per function                                             |
| `cognitive-complexity` | 15 per function                                                         |
| `parse-error`          | Files must parse. Other checks do not run on a file that does not parse |

Definitions:

- **Directory entry:** a source file, or a subdirectory that contains source files.
  Other files, such as snapshots, data, and lockfiles, are not counted.
- **Comment block:** comments on adjacent lines. A blank line or a code-only line
  ends the block. Trailing comments count.
- **Doc comment:** Rust `///`, `//!`, `/** */`, and `/*! */`; JavaScript and
  TypeScript `/** */`; Go comments; and Python docstrings of modules, classes, and
  functions.
  A JavaScript or TypeScript `/** */` comment is a doc comment only when it is first
  in the file or directly before a declaration or a member. At other positions it is
  a normal comment. A Go `//` or `/* */` comment is a doc comment only when it ends on
  the line directly before a top-level `func`, method, `type`, `var`, `const`, or
  `package`. A blank line between them makes it a normal comment.
- **Directive:** a Go line that starts with `//go:` or `//nolint`. A directive is not
  counted in a comment block, and it has no width limit.
- **Comment width:** a line that ends with a URL is exempt when the URL starts
  within the limit, because a URL cannot wrap.
- **Code line:** a line with a character outside comments and docstrings.
- **Function:** an outermost function or method. Nested functions and closures are
  measured as part of the function that contains them. Go `_test.go` files follow the
  same limits as other files.
- **Test suite:** the callback of a JavaScript or TypeScript call whose name has
  `describe` or `suite`, such as `describe`, `describe.each`, and `test.describe`.
  A suite is not a function. The functions inside it are measured.
- **Cognitive complexity:** the definition in G. Ann Campbell's white paper
  [Cognitive Complexity](https://www.sonarsource.com/docs/CognitiveComplexity.pdf).
  Recursion is not counted, because a call cannot be resolved from syntax alone.
  Rust `let ... else` counts as an `else`, a Rust let chain counts as one run of `&&`,
  a Python comprehension `if` adds 1, and a Go `switch`, `select`, `goto`, and labeled
  `break` or `continue` add 1.

Files and extensions:

| Language   | Extensions                    |
| ---------- | ----------------------------- |
| Rust       | `.rs`                         |
| Go         | `.go`                         |
| Python     | `.py`, `.pyi`                 |
| JavaScript | `.js`, `.mjs`, `.cjs`, `.jsx` |
| TypeScript | `.ts`, `.mts`, `.cts`, `.tsx` |

structlint skips files that Git ignores, and hidden files and directories. It reads
`.gitignore` files also outside a Git repository.

structlint also skips generated and vendored files. A file is generated or vendored
when a `.gitattributes` file sets the `linguist-generated` or `linguist-vendored`
attribute for it:

```gitattributes
src/schema_pb.rs linguist-generated
third_party/** linguist-vendored
```

These are the attributes that GitHub uses to hide generated files in a diff. Do not
set them on a file that a person or an agent writes.

## TypeScript grammar

The parser pins reviewed commit `2890bf7fc3e276a94a89580c190e31edfb0e50cc` of
[upstream PR #375](https://github.com/tree-sitter/tree-sitter-typescript/pull/375).
The official 0.23.2 grammar rejects valid calls such as
`importOriginal<typeof import("module")>()`
([issue #367](https://github.com/tree-sitter/tree-sitter-typescript/issues/367)).
Remove the fork after an official release includes the fix. Its Rust API, build scripts,
dependencies, and license are unchanged. The repository source allowance is recorded
with a reason in the root `repoctl.toml`; it does not disable unknown-source denial.

Inline import types inside generic arrow parameter annotations can still hit a grammar
limitation. Use the equivalent type-only import without dropping generic parameters:

```tsx
import type { AreaProps } from "recharts";
const Area = <Point, Axis>(_props: AreaProps<Point, Axis>) => <div />;
```

The JSX grammar rejects a bare `&` in an attribute string, such as
`href="?a=1&b=2"`, but TypeScript accepts it. structlint masks each such `&` in a copy of
the text before it parses, so the byte offsets and line numbers stay the same.

Malformed syntax still fails. Parsed files retain every structure limit; no source
ranges or test files are omitted.

## Usage

```sh
structlint [PATH]...
```

The default `PATH` is the current directory. Each problem prints as
`path:line: rule: message`. After the problems, each rule that has a problem prints
one `help: rule: fix` line with the fix that the rule expects. Exit status is 0 if
there are no problems, 1 if there are problems, and 2 on an error.

## Development

See the [repository README](../../README.md).

## Add a language

1. Add the tree-sitter grammar crate to `crates/structlint/Cargo.toml`.
2. Add a syntax table in `src/lang/`. It maps the grammar's node kinds to functions,
   branches, comments, and the other groups of `Syntax`.
3. Add a `Language` variant and its file extensions in `src/lang/mod.rs`.
4. Add complexity and comment tests for the language in `tests/checks/`.
