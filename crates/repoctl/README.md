# repoctl

The runner of the toolchain. It lists the files of a Git repository, selects the tools
that match the files, and runs them with fixed versions and fixed settings. See the
[design](../../docs/design.md).

## Commands

| Command                  | Effect                                                                                             |
| ------------------------ | -------------------------------------------------------------------------------------------------- |
| `repoctl check`          | Runs the `check` command of each selected tool. Changes no file                                    |
| `repoctl check --staged` | The same, with the files of the next commit only                                                   |
| `repoctl fix`            | Writes the generated config files, runs the `fix` command of each selected tool, then runs `check` |
| `repoctl tools`          | Lists the selected tools, their versions, and the files that selected them                         |
| `repoctl tools --all`    | Lists each tool of the table, one line for each tool                                               |
| `repoctl hook install`   | Writes the pre-commit hook, which runs `repoctl check --staged`                                    |

Run repoctl in a Git repository. It uses the tracked files and the untracked files that
Git does not ignore. Files that `.gitattributes` marks as `linguist-generated` or
`linguist-vendored` are not checked.

With `--staged`, the tools get the staged files. A staged file that also has unstaged
changes stops repoctl with exit status 2: stage or revert the changes. The check for
generated and other config files uses all files. `fix --staged` is not valid.

`repoctl hook install` writes the hook to the path that
`git rev-parse --git-path hooks/pre-commit` prints. It does not change a different hook
and exits with 2.

## Exceptions

A project can have a `repoctl.toml` in the repository root. Each entry has a `reason`.
Unknown keys are errors.

```toml
[[skip]]
tool = "ruff"
path = "data/raw/" # a trailing "/" means a directory
reason = "Raw third-party data"

[[rules]]
tool = "ruff"
key = "lint.flake8-tidy-imports.banned-api"
value = { "os.system" = { msg = "Use subprocess.run" } }
reason = "Use subprocess.run"
```

- `skip` removes a path from the file list of one tool. A `skip` that matches no file is
  an error.
- `rules` adds a stricter setting to the generated config of one tool. Each tool allows
  only some keys: for ruff, `lint.flake8-tidy-imports.banned-api` and
  `lint.flake8-import-conventions.banned-from`. A key that the generated config already
  has is an error. Entries for the same key are merged: arrays and tables are joined.

## Tools

| Tool       | Source               | Files                                           |
| ---------- | -------------------- | ----------------------------------------------- |
| structlint | Built in             | Rust, Python, JavaScript, and TypeScript source |
| ruff       | mise, pinned version | Python                                          |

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

| Status | Meaning                                                                                                                                                    |
| ------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 0      | All selected tools passed                                                                                                                                  |
| 1      | A tool failed, or a generated file is not up to date                                                                                                       |
| 2      | repoctl could not run: no Git repository, no mise, a failed install, an unknown command, an invalid `repoctl.toml`, or a staged file with unstaged changes |

Messages of status 2 go to stderr. All other output goes to stdout.
