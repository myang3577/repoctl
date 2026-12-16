# repoctl

The runner of the toolchain. It lists the files of a Git repository, selects the tools
that match the files, and runs them with fixed versions and fixed settings. See the
[design](../../docs/design.md).

## Commands

| Command                  | Effect                                                                                                                       |
| ------------------------ | ---------------------------------------------------------------------------------------------------------------------------- |
| `repoctl check`          | Runs the `check` command of each selected tool. Changes no file                                                              |
| `repoctl check --staged` | The same, with the files of the next commit only                                                                             |
| `repoctl fix`            | Writes the generated config files, runs the `fix` command of each selected tool, then runs `check`                           |
| `repoctl tools`          | Lists the selected tools, their versions, and the files that selected them, then the tool of each category for each language |
| `repoctl tools --all`    | Lists each tool of the table and its pinned runtime and package versions                                                     |
| `repoctl hook install`   | Writes the pre-commit hook, which runs `repoctl check --staged`                                                              |

Run repoctl in a Git repository. It uses the tracked files and the untracked files that
Git does not ignore. Files that `.gitattributes` marks as `linguist-generated` or
`linguist-vendored` are not checked. A file that no language of repoctl covers is skipped
with no message. Only the tools for all files, such as typos and gitleaks, check it. Add a
`target/` directory to `.gitignore`.

gitleaks scans through Git. `repoctl check` scans the staged changes, the unstaged changes,
and the commits of `HEAD` that are not on the remote default branch (the ref that
`origin/HEAD` points to). Without a remote default branch, it scans all commits of `HEAD`.
It does not scan untracked files: the hook scans them when they are staged. In CI, fetch the
default branch (for example `fetch-depth: 0`) and run `git remote set-head origin --auto`,
because `actions/checkout` does not create `origin/HEAD`.

The files that oxfmt formats need LF line endings, because oxfmt has no `auto` mode. Put
`* text=auto eol=lf` in `.gitattributes`. Without it, `repoctl check` fails on Windows with
`core.autocrlf=true`.

With `--staged`, the tools get the staged files, and the tool set is the same as in a full
check. gitleaks scans the staged changes with one run. A tool that needs all its files, such as
osv-scanner, runs when a staged file matches its globs, and then gets all its files. A
staged file that also has unstaged changes stops repoctl with exit status 2: stage or revert
the changes. The check for generated and other config files uses all files. `fix --staged`
is not valid.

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

[[allow]]
tool = "oxlint"
rule = "eslint/no-console"
path = "src/server/observability/server-logger.ts"
reason = "The log sink. Vercel reads the log level from the console method."

[[rules]]
tool = "ruff"
key = "lint.flake8-tidy-imports.banned-api"
value = { "os.system" = { msg = "Use subprocess.run" } }
reason = "Use subprocess.run"
```

- `skip` removes a path from the file list of one tool. A `skip` that matches no file is
  an error.
- `allow` turns one rule off for a path of one tool. oxlint and deptry support it. For
  oxlint it is an override in the generated config. The path follows `skip`. The rule must be
  on in the generated config, and the same entry two times is an error.
- `allow` for deptry turns one rule off for one package of one project. `path` is the
  `pyproject.toml` of the project, `rule` is a deptry rule (`DEP001` to `DEP005`), and
  `package` is one package name. Use it for a package that deptry cannot see, such as a
  dependency that another package imports at run time:

  ```toml
  [[allow]]
  tool = "deptry"
  rule = "DEP002"
  path = "python/pyproject.toml"
  package = "tensorboard"
  reason = "torch.utils.tensorboard imports it at run time."
  ```

- `rules` adds a supported setting to the generated config of one tool. Most keys make
  checks stricter; explicit Knip declarations, known Git sources, and named duplicate crate
  versions are exceptions.
  Each tool allows only some keys: for ruff, `lint.flake8-tidy-imports.banned-api` and
  `lint.flake8-import-conventions.banned-from`. A key that the generated config already
  has is an error. Entries for the same key are merged: arrays and tables are joined.
- `words` adds a word that typos accepts: `[[words]]` with `word` and `reason`.
- `licenses` adds a license that cargo-deny accepts: `[[licenses]]` with `license` and
  `reason`. A license that the base list has is an error.

The keys of `rules` for oxlint are `rules.eslint/no-restricted-imports`,
`rules.eslint/no-restricted-globals`, and `rules.typescript/no-restricted-types`. The value is
the complete setting of the rule, such as `["error", { paths = [...] }]`. A key can be set
one time.

A `rules` entry for oxlint can have `files`, an array of globs relative to the repository
root. The entry then becomes an `overrides` entry of the generated config, after the
overrides of repoctl, and the rule applies to the matching files only. Use it for an import
boundary. `files` must not be empty, and each glob must match a tracked file. Entries for the
same key with different `files` are all kept.

```toml
[[rules]]
tool = "oxlint"
key = "rules.eslint/no-restricted-imports"
files = ["src/components/**"]
value = [
  "error",
  { patterns = [
    { group = [
      "**/features/**",
    ], message = "A component must not import a feature." },
  ] },
]
reason = "Components must not depend on features"
```

An override replaces the options of a rule for the files that it matches, so repoctl merges
the global entry for the same key into each override. For `no-restricted-imports`, the `paths`
and `patterns` arrays are joined, global first. For `no-restricted-globals`, the lists are
joined. For `no-restricted-types`, the `types` maps are joined, and the entry with `files`
wins for the same type name. The severity is the one of the entry with `files`. When the
`files` of two entries overlap, the last entry wins. oxlint has no
`import/no-restricted-paths`, so `no-restricted-imports` with `patterns` checks the text of the
import path (`**/features/**` matches `../features/x/Thing`), not the resolved path.

The shared oxlint config has the plugins `react`, `jsx-a11y`, and `react-perf`. All of their
rules in the categories that repoctl enables are on, and so are some selected rules of the
restriction category. The config turns off `react/react-in-jsx-scope` (the automatic JSX
runtime needs no import), `react/hooks`, and `react/exhaustive-effect-dependencies` (they
duplicate `react/rules-of-hooks` and `react/exhaustive-deps`).

A `skip` for a tool that runs in directories, such as Clippy, is an error. The keys of
`rules` for Clippy are `disallowed-types`, `disallowed-methods`, and `disallowed-macros`.

For cargo-deny, `sources.allow-git` declares known repository URLs with a reason, and
`bans.skip` names duplicate crate versions, and `advisories.ignore` names accepted advisories.
Unknown Git sources and registries stay denied, and Git dependencies must use a `rev` specifier.
A repository allowance is not commit approval: cargo-deny compares normalized host/path,
not scheme, port, or exact commit, and `rev` does not require a full hash. Pin and review
full commits in Cargo.toml and Cargo.lock. Exceptions cannot relax either deny or the
revision requirement. New keys can extend an existing config table without replacing
its original values or comments.

A `bans.skip` value is an array of tables, such as
`{ crate = "syn@2.0.119", reason = "Tauri needs this version." }`. Each entry names one
crate version and a reason. Every other duplicate stays denied.

An `advisories.ignore` value is an array of tables, such as
`{ id = "RUSTSEC-2026-0192", reason = "A transitive crate is unmaintained." }`. Each entry
names one advisory and a reason. Every other advisory, and every yanked crate, stays denied.

### Knip project scope

repoctl generates a Knip `project` list for each discovered Node package from its owned
JavaScript and TypeScript files and its CSS files, so that dependencies named in CSS, such
as `@import "tailwindcss";`, count as used. `repoctl fix` runs Knip with
`--fix-type exports,types`: it never removes a dependency, because Knip cannot see every use
of one. A generated report filter excludes files outside the repository inventory, including
Git-ignored, generated, and vendored files. Knip still follows imports and
framework plugins: this is a report boundary, not an import sandbox.
Dependency and binary findings from owned package manifests remain enabled.

Declare additional standalone entrypoints and externally managed commands in `repoctl.toml`:

```toml
[[rules]]
tool = "knip"
key = "entry"
value = ["scripts/maintenance.ts"]
reason = "Maintenance command invoked directly by an operator."

[[rules]]
tool = "knip"
key = "ignoreBinaries"
value = ["task"]
reason = "Task is pinned and installed through mise, not npm."
```

Entrypoints must be exact discovered source paths relative to the repository root, not
globs, and each must have a discovered owning `package.json`. Workspace directory names
with glob characters are rejected instead of applying another package's settings.
Entrypoints supplement Knip's default entries and framework discovery; they do not disable
import or dependency checks. Binary names must be explicit. Each key can be set once.
Knip retains its default export policy for entrypoints. Do not declare ordinary unused
source files as entrypoints to hide findings.

Run `repoctl fix` and commit `knip.jsonc` after adding or removing repository files.
`repoctl check --staged` checks configuration drift against the full inventory too.

## Tools

| Tool              | Source                                       | Files                                                                                      |
| ----------------- | -------------------------------------------- | ------------------------------------------------------------------------------------------ |
| rustfmt           | The Rust pin of the project                  | Rust                                                                                       |
| Clippy            | The Rust pin of the project                  | Each Cargo root                                                                            |
| cargo-machete     | mise, pinned version                         | Each Cargo root                                                                            |
| cargo-deny        | mise, pinned version                         | Each Cargo root. Advisories, yanked crates, licenses, bans, and sources. Needs the network |
| osv-scanner       | mise, pinned version                         | Lock files except `Cargo.lock`, and `go.mod`, one run. Needs the network                   |
| oxfmt             | mise, pinned version                         | Markdown, TypeScript, JavaScript, JSON, YAML, TOML, and HTML. Not lock files               |
| oxlint            | mise, pinned version, with Node and tsgolint | TypeScript and JavaScript. Type-aware rules                                                |
| tsc               | The Node pin of the project                  | Each directory with a `tsconfig.json`                                                      |
| knip              | The Node pin of the project                  | Each Node package root                                                                     |
| markdownlint-cli2 | mise, pinned version, with Node              | Markdown                                                                                   |
| yamllint          | mise, pinned version, with uv                | YAML. The rules for the layout are off, because oxfmt owns it                              |
| actionlint        | mise, pinned version, with ShellCheck        | GitHub Actions workflows. ShellCheck checks the `run` scripts                              |
| zizmor            | mise, pinned version                         | GitHub Actions workflows, `action.yml`, and `dependabot.yml`. Offline, pedantic persona    |
| tombi             | mise, pinned version                         | TOML. Schema checks. Downloads SchemaStore schemas, cached for 24 hours                    |
| html-validate     | mise, pinned version, with Node              | HTML. The `recommended` and `prettier` presets                                             |
| biome             | mise, pinned version, with Node              | CSS: format and lint. Tailwind directives parse. JSON: lint only                           |
| structlint        | Built in                                     | Rust, Go, Python, JavaScript, and TypeScript source                                        |
| ruff format, ruff | mise, pinned version                         | Python. Both use one `ruff.toml`                                                           |
| ty                | mise, pinned version                         | Each directory with a `pyproject.toml`                                                     |
| vulture           | mise, pinned version, with uv                | Python, one run for all files                                                              |
| deptry            | The uv pin of the project                    | Each directory with a `pyproject.toml`                                                     |
| gofmt             | The Go pin of the project                    | Go                                                                                         |
| golangci-lint     | mise, pinned version                         | Each directory with a `go.mod`. All linters                                                |
| deadcode          | mise, pinned version, with Go                | Each directory with a `go.mod`. Output fails                                               |
| go-vet            | The Go pin of the project                    | Each directory with a `go.mod`                                                             |
| go-mod-tidy       | The Go pin of the project                    | Each directory with a `go.mod`                                                             |
| typos             | mise, pinned version                         | All files                                                                                  |
| gitleaks          | mise, pinned version                         | Staged and unstaged changes, branch commits                                                |
| jscpd             | mise, pinned version, with Node              | Source files, one run for all files                                                        |
| lychee            | mise, pinned version                         | Markdown. Offline                                                                          |

tsc and knip need `node_modules` in their directory, and `typescript` and `knip` in the
project. Without `node_modules`, repoctl stops with exit status 2 and prints the step. repoctl
checks that each `tsconfig.json` has the compiler options of repoctl, such as `strict`.

ty needs `.venv` and deptry needs `uv.lock` in their directory. Without them, repoctl stops
with exit status 2 and prints the step. deptry runs as `uv run --locked --with deptry==<version>`,
so it syncs `.venv` and can build the project.

biome checks `.css`, `.json`, and `.jsonc` files. For JSON it only lints, because oxfmt
formats JSON. The generated `biome.json` turns off the other languages of Biome, because oxfmt
and oxlint own them. It parses Tailwind directives, such as `@theme` and `@apply`.
`repoctl fix` applies safe Biome fixes only. A comment in a `.json` file is an error, except
in the files that Biome knows as JSONC, such as `tsconfig.json` and `.vscode/settings.json`.

oxfmt does not add a trailing comma in a `.jsonc` file, because some JSONC readers reject it.

zizmor runs with `--offline`, `--no-ignores`, and the generated `zizmor.yml`, so the result is
the same on each machine and a `# zizmor: ignore` comment has no effect. Its audits that need
the GitHub API, such as the audit of known vulnerable actions, do not run. The generated config
turns off the `self-repository` audit: it asks for `uses: $/...`, which actionlint rejects.
actionlint does not run pyflakes, so the result does not depend on the tools on `PATH`.

tombi checks a TOML file against its schema. The schemas of `Cargo.toml` and `pyproject.toml`
are built in. For other files, such as `mise.toml`, tombi downloads the SchemaStore catalog
and caches it for 24 hours, so the first check needs the network.

deadcode reports dead code with exit status 0, so repoctl fails the run when deadcode prints
anything. repoctl chooses the command for each module: `deadcode ./...` when a non-test `.go`
file has the package `main`, else `deadcode -test ./...` when the module has a `_test.go`
file, else deadcode does not run. golangci-lint already runs staticcheck.

A `Project` tool, such as rustfmt and Clippy, needs a `mise.toml` in the repository that
pins the toolchain. If the pin is missing, repoctl stops with exit status 2 and prints
the line to add:

```toml
[tools]
rust = { version = "1.99.1", profile = "minimal", components = "clippy,rustfmt" }
```

Clippy needs the lint levels of repoctl in the `[workspace.lints]` table of the
workspace, and `[lints] workspace = true` in each member. A package that is not in a
workspace needs them in its `[lints]` table. `repoctl check` reports the missing lints.

repoctl installs a tool from mise when a selected file needs it. It needs
[mise](https://mise.jdx.dev/getting-started.html) on `PATH` for these tools.

## Generated config files

A tool with settings gets them from a file that repoctl generates, such as `ruff.toml`.
`repoctl fix` writes the file. `repoctl check` fails when the file is missing or
different, and when another config file of the tool exists, such as a `ruff.toml` in a
subdirectory. Commit the generated files. When a tool is no longer selected, such as Biome
after the last JSON file is removed, `repoctl check` fails on its generated file and
`repoctl fix` removes it. A file at the same path that the project wrote stays.

The generated `ruff.toml` is in the repository root, and ruff reads `requires-python` and
the `src` layout only from a `pyproject.toml` next to its config file. Thus repoctl writes
these values from each `pyproject.toml` of the repository:

- `src` has the directory of each `pyproject.toml` and its `src` directory, so that ruff
  sorts the imports of the project packages as first-party imports.
- `target-version` is the lowest Python version of `requires-python`, as ruff finds it.
  When the projects have different versions, the root project gives `target-version`, and
  each other project gets its version in `per-file-target-version` for the files below its
  directory. A project inside a project with a different version stops repoctl with exit
  status 2, because ruff has no order for two globs that match one file.

A `pyproject.toml` with no `requires-python`, or with no lower bound in it, gives no
version. Run `repoctl fix` after a change of a `requires-python` or of the set of
`pyproject.toml` files.

## Output and exit status

Each run that fails or prints output has a header, `== <tool> (<N> files)`, followed by
the output of the tool. A tool prints its output when its last run finishes.

When stdout is a terminal and `TERM` is not `dumb`, `repoctl check` also shows one line
for each selected tool, in table order, and updates the lines in place. A line shows
`waiting`, a spinner with the run time (and `N of M` runs for a tool with more than one
run), `✓` with the time, or `✗` with the time. The output blocks print above the list.
At the end, the list stays on the screen, followed by a line such as
`16 passed, 1 failed in 9.3s`. `NO_COLOR` turns off the colors. `repoctl fix` shows
`fixing: <tool>` while a fix command runs.

In any other case (CI, a pipe, the pre-commit hook without a terminal), repoctl prints
no escape codes and does not update lines. It prints the output of each tool when the
tool finishes, in finish order. A summary line for each selected tool, in table order,
ends the output.

| Status | Meaning                                                                                                                                                                                               |
| ------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 0      | All selected tools passed                                                                                                                                                                             |
| 1      | A tool failed, or a generated file is not up to date                                                                                                                                                  |
| 2      | repoctl could not run: no Git repository, no mise, a failed install, a toolchain that the project does not pin, an unknown command, an invalid `repoctl.toml`, or a staged file with unstaged changes |

Messages of status 2 go to stderr. All other output goes to stdout.
