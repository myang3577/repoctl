# repoctl

One toolchain for all personal projects: the same checks, with the same settings, in
each repository and for each language.

## Status

The runner works for structlint, the tools for all files, the Rust tools, the Markdown
tools, the CSS tools, the TypeScript and JavaScript tools, the Python tools, and the Go tools.

| Crate                                       | Purpose                                                                        | State                                                                                                                                                                                                      |
| ------------------------------------------- | ------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [`structlint`](crates/structlint/README.md) | Structure limits for Rust, Go, Python, JavaScript, and TypeScript source files | Works                                                                                                                                                                                                      |
| [`repoctl`](crates/repoctl/README.md)       | Runner that detects the languages of a repository and runs each check          | Works for structlint, the tools for all files, and the Rust, Markdown, CSS, TypeScript, JavaScript, Python, and Go tools. `--staged`, `hook install`, and the exception file work. Other tools are planned |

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

| Category            | Rust                | TypeScript and JavaScript               | Python                      | Go                                    | Markdown                                           | CSS                                                |
| ------------------- | ------------------- | --------------------------------------- | --------------------------- | ------------------------------------- | -------------------------------------------------- | -------------------------------------------------- |
| Format              | rustfmt (Project)   | oxfmt 0.78.0                            | ruff format 0.17.4          | gofmt (Project)                       | oxfmt 0.78.0                                       | biome 2.5.15                                       |
| Lint                | Clippy (Project)    | oxlint 1.93.0, oxlint-tsgolint 7.0.2006 | ruff 0.17.4                 | golangci-lint 2.15.0                  | markdownlint-cli2 0.24.0                           | biome 2.5.15                                       |
| Type check          | Clippy (Project)    | tsc (Project)                           | ty 0.0.101                  | go-vet (Project)                      | Not applicable: Markdown has no code               | Not applicable: CSS has no code                    |
| Dead code           | Clippy (Project)    | knip (Project)                          | vulture 2.16                | golangci-lint 2.15.0, deadcode 0.52.0 | Not applicable: Markdown has no code               | Not applicable: CSS has no code                    |
| Unused dependencies | cargo-machete 0.9.2 | knip (Project)                          | deptry 0.25.1 (Project, uv) | go-mod-tidy (Project)                 | Not applicable: no dependencies                    | Not applicable: no dependencies                    |
| Dependency audit    | osv-scanner 2.7.1   | osv-scanner 2.7.1                       | osv-scanner 2.7.1           | osv-scanner 2.7.1                     | Not applicable: no dependencies                    | Not applicable: no dependencies                    |
| Structure           | structlint          | structlint                              | structlint                  | structlint                            | Not applicable: structlint checks source code only | Not applicable: structlint checks source code only |

cargo-deny 0.20.2 also checks Rust licenses, banned crates, and crate sources.

For Go, the tool is `deadcode`: repoctl fails it when it prints anything, because it exits
with 0 when it finds dead code. It runs `deadcode ./...` in a module with a `main` package,
`deadcode -test ./...` in a module with tests only, and does not run in another module.
osv-scanner reads `go.mod`.

For CSS, `biome check` formats and lints `.css` files only. The generated `biome.json` turns
off the other languages of Biome, because oxfmt and oxlint own them. It parses Tailwind
directives, such as `@theme` and `@apply`. `repoctl fix` applies safe fixes only.

structlint is built into repoctl, so it has no version.

### Tools for all files

| Tool     | Purpose        | Version |
| -------- | -------------- | ------- |
| typos    | Spelling       | 1.52.2  |
| gitleaks | Secrets        | 8.30.1  |
| jscpd    | Duplicate code | 5.4.3   |
| lychee   | Links          | 0.24.2  |

## Knip project scope

repoctl generates a Knip `project` list for each discovered Node package from its owned
JavaScript and TypeScript files. A generated report filter excludes files outside the
repository inventory, including Git-ignored, generated, and vendored files. Knip still
follows imports and framework plugins: this is a report boundary, not an import sandbox.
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

The spelling checker and fixer both use `--force-exclude` so explicit file paths
still respect the tool's binary exclusions. The fixer must not rewrite binary assets.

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

The shared lint policy supports both Node and browser code. It requires the `node:` import
protocol but does not impose a browser-only ban on Node modules. Test setup uses hooks:
`vitest/no-hooks` is off, and `vitest/require-hook` applies only to `.test` and `.spec`
files in all supported JavaScript and TypeScript extensions. TypeScript and JSX filenames
accept PascalCase or kebab-case; other JavaScript filenames retain kebab-case enforcement.

The readonly-parameter rule stays at error level. It exempts the named native DOM/canvas handles,
the DOM fetch types `RequestInit`, `Response`, and `AbortSignal`, and the React types that render
and `forwardRef` use (`ForwardedRef`) in the shared Oxlint template. Types of other libraries are
in library profiles (see below). DOM APIs require
writable handles; React owns render-object internals. Matching uses the declaration source, not an
unrestricted name match. Application records, arrays, maps, sets, refs, events, and CSS property
inputs retain their readonly checks. This shared policy is not a project rule override.

Type-only imports use a separate `import type` statement. `eslint/no-duplicate-imports`
allows one value import and one type-only import from the same module. Duplicate value
imports and duplicate type-only imports from one module still fail.

`eslint/no-void` allows `void` as a statement, so `void promise;` marks a promise that a
synchronous handler does not await, as `typescript/no-floating-promises` requires.
`eslint/id-length` accepts `x` and `y`, which library APIs use as coordinate keys.
`eslint/one-var` is `never`, because a `useMemo` that depends on a `useCallback` of the same
multi-declarator `const` fails `react/preserve-manual-memoization`.
`jsx-a11y/prefer-tag-over-role` is off, because design-system widgets that follow the WAI-ARIA
patterns cannot use native elements. The other a11y rules still check them.
`import/no-unassigned-import` allows side-effect `register` modules, such as
`source-map-support/register.js`, and stylesheet imports (`*.css`).
`vitest/valid-title` sets `allowArguments`, so `describe(fn)` satisfies
`vitest/prefer-describe-function-title`.
Tests use `toBe(true)` and `toBe(false)`: `vitest/prefer-strict-boolean-matchers` is on,
and the contradicting `prefer-to-be-truthy` and `prefer-to-be-falsy` are off.
`typescript/require-await` replaces the base `eslint/require-await`.

### Exception policy and library profiles

A shared exception (a rule that is off, a rule option, or an allow-list entry) is accepted only
when two enabled rules contradict or one duplicates another, or when a platform or library type
or API cannot be changed. Each exception needs a probe. "The fix is large" is never a reason.

An exception for one library is a library profile: oxlint config entries that repoctl adds only
when the package is in `dependencies`, `devDependencies`, `peerDependencies`, or
`optionalDependencies` of a tracked `package.json`. The profiles are data in
`crates/repoctl/src/tools/configs/oxlint.profiles.json`. Profiles exist for `aws-cdk-lib`,
`constructs`, `typescript`, `typescript-api`, `@tanstack/react-router`, `@tanstack/router-core`,
`framer-motion`, `motion`, `three`, and `@react-three/fiber`. The generated `.oxlintrc.json`
depends on the dependency set, so run `repoctl fix` after a dependency change. See `docs/design.md`.

Markdown heading checks recognize only a top-level YAML `title` as a document title.
A nested key such as `typography.title` does not replace the heading. Vulture recognizes
`@pytest.fixture` as a dynamic entrypoint; unused locals inside fixtures and unrelated
unused functions remain checked.

In this repository, run `cargo run --locked -p repoctl -- fix`. osv-scanner needs the network.

To update the tools in `mise.toml` and the crates in each `Cargo.toml` and in
`Cargo.lock` to their latest versions, major versions included, run:

```sh
task deps:update
```

The task also shows the pinned and the latest version of each tool that repoctl
installs. The tool table in `crates/repoctl/src/tools/table.rs` is updated by hand.

## Release

After `ci` passes for a push to `main`, `.github/workflows/release.yml` builds and
publishes the next patch release. The first release is `v0.0.1`. A failed CI run does
not release. Release jobs are serialized, with up to 100 pending runs, so concurrent
pushes do not allocate the same version. Releases follow CI completion order.

Each release contains macOS (arm64 and x86-64), Linux (arm64 and x86-64), and Windows
(x86-64) binaries, with SHA-256 checksums. Archives are `tar.gz` on Unix and `zip` on
Windows. Publication happens only after all builds pass. A draft keeps incomplete
uploads out of `latest`.

The release tag points to the checked source commit. The build stamps the release
version into the repoctl manifest and lockfile before compilation, so
`repoctl --version` matches the tag. It does not push a version-bump commit or start
another CI run. The manifest in Git retains the initial development version.

### Install in another repository

Add this entry to its `mise.toml`:

```toml
[tools]
"github:myang3577/repoctl" = { version = "latest", minimum_release_age = "0s" }
```

This repository is private. Supply `GITHUB_TOKEN` with read access to its contents
and attestations (mise checks GitHub's artifact attestation API). A token with only
contents access can download the asset but fail verification with HTTP 403. Do not
commit the token. Then run:

```sh
mise install github:myang3577/repoctl
mise exec -- repoctl --version
```

`minimum_release_age = "0s"` disables mise's default 24-hour release delay for
repoctl only, so a new release is immediately eligible. Other tools keep their
configured delay.

`latest` selects a published release, not a moving source branch. To refresh an
existing installation, run `mise upgrade github:myang3577/repoctl`. Normal commands
do not automatically check for a new release. Pin a release number instead of
`latest` when reproducibility or a rollback is required.

### Manual release when hosted CI is unavailable

Use a clean, isolated worktree of the `main` commit to release. Authenticate `gh`
with write access to repository contents. Run local checks before stamping:

```sh
mise install
mise exec -- task check
git fetch origin main --tags
version=$(bash scripts/release.sh next-version)
sha=$(git rev-parse HEAD)
bash scripts/release.sh set-version "$version"
target=$(mise exec -- rustc -vV | sed -n 's/^host: //p')
mise exec -- cargo build --locked --release --package repoctl --target "$target"
bash scripts/release.sh package "$version" "$target"
"target/$target/release/repoctl" --version
```

This builds only the host target. Copy the archives and checksum files from other
manually tested targets into `dist/` before publication, or state the limited
platform support in the release notes. Verify all checksums, then publish:

```sh
(cd dist && shasum -a 256 --check ./*.sha256)
gh release create "v$version" dist/* --target "$sha" --title "v$version" \
  --notes "Manual release; see validation and supported targets in the PR." --draft
gh release edit "v$version" --draft=false --latest
```

Do not run a manual release while the automatic release job is active. If upload
or publication fails, inspect the draft and either finish it or delete it before
retrying. Do not replace assets on a published version. Discard the local stamped
manifest and lockfile changes after the manual release.

Update the action versions in `.github/workflows/ci.yml` and
`.github/workflows/release.yml` by hand. Find each latest
release with `gh api repos/<owner>/<repo>/releases/latest --jq .tag_name`.
