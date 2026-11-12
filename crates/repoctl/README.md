# repoctl

The runner of the toolchain. It lists the files of a Git repository, selects the tools
that match the files, and runs them with fixed versions and fixed settings. See the
[design](../../docs/design.md).

## Commands

| Command | Effect |
| --- | --- |
| `repoctl check` | Runs the `check` command of each selected tool. Changes no file |
| `repoctl fix` | Writes the generated config files, runs the `fix` command of each selected tool, then runs `check` |
| `repoctl tools` | Lists the selected tools, their versions, and the files that selected them |
| `repoctl tools --all` | Lists each tool of the table, one line for each tool |

Run repoctl in a Git repository. It uses the tracked files and the untracked files that
Git does not ignore. Files that `.gitattributes` marks as `linguist-generated` or
`linguist-vendored` are not checked.

## Tools

| Tool | Source | Files |
| --- | --- | --- |
| structlint | Built in | Rust, Python, JavaScript, and TypeScript source |
| ruff | mise, pinned version | Python |

repoctl installs a tool from mise when a selected file needs it. It needs
[mise](https://mise.jdx.dev/getting-started.html) on `PATH` for these tools.

## Generated config files

A tool with settings gets them from a file that repoctl generates, such as `ruff.toml`.
`repoctl fix` writes the file. `repoctl check` fails when the file is missing or
different, and when another config file of the tool exists, such as a `ruff.toml` in a
subdirectory. Commit the generated files.

## Output and exit status

Each run that fails or prints output has a header, `== <tool> (<N> files)`, followed by
the output of the tool. A summary line for each selected tool ends the output.

| Status | Meaning |
| --- | --- |
| 0 | All selected tools passed |
| 1 | A tool failed, or a generated file is not up to date |
| 2 | repoctl could not run: no Git repository, no mise, a failed install, or an unknown command |

Messages of status 2 go to stderr. All other output goes to stdout.
