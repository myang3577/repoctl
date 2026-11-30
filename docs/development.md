# Development

This document is for work on repoctl itself. For use in a project, see the
[README](../README.md).

## Checks

Install the tools with `mise install`, then run all checks:

```sh
task check
```

`task check` runs:

1. `repoctl check` on this repository, from source. The Go tools run on the fixture module
   in `crates/repoctl/tests/fixtures/`. The lint levels in the root `Cargo.toml` and the
   settings in the generated config files are the settings of repoctl.
2. The tests through `cargo llvm-cov`. The task fails below 95% line coverage.
3. The tests of the release script.

To write the generated config files and apply the fixes in this repository, run
`cargo run --locked -p repoctl -- fix`. osv-scanner and cargo-deny need the network.

## Automatic fixes

`repoctl fix` runs the formatters again after the other fixers, so lint fixes do not leave
formatting drift. typos uses `--force-exclude`, so explicit file paths still respect its
binary exclusions. The fixer must not change binary assets.

Oxlint 1.93.0 has unsafe fixes even with ordinary `--fix`. repoctl leaves out these six
rules from the fix pass only:

- `vitest/consistent-test-it`: can leave missing test imports.
- `vitest/prefer-called-with`: can change assertions that have arguments.
- `vitest/prefer-strict-boolean-matchers`: can change numeric truthiness assertions.
- `vitest/prefer-mock-return-shorthand`: can capture mutable state and reuse a result.
- `unicorn/prefer-dom-node-dataset`: can break `Element` types and change missing values.
- `unicorn/no-useless-undefined`: can remove required argument positions.

`repoctl check` still enforces all six rules. Fix their findings by hand, without a change
in behavior. These safeguards do not prove that every other fix is safe: review automatic
changes and run the tests.

## Shared rule policy

The shared oxlint config supports both Node and browser code:

- The `node:` import protocol is required. Node modules are not banned.
- `vitest/no-hooks` is off. `vitest/require-hook` applies only to `.test` and `.spec` files.
- TypeScript and JSX file names can be PascalCase or kebab-case. Other JavaScript file names
  must be kebab-case.

The readonly-parameter rule stays at error level. It exempts:

- the named native DOM and canvas handles, because DOM APIs need writable handles
- `Uint8Array`: `Readonly<Uint8Array>` and `Pick<Uint8Array, "buffer">` fail, and a readonly
  structural type is not accepted by the platform APIs that take bytes
- the DOM fetch types `RequestInit`, `Response`, and `AbortSignal`
- the React types of render and `forwardRef` (`ForwardedRef`), because React owns their
  internals

The match uses the declaration source, not only the name. Types of other libraries are in
library profiles. Application records, arrays, maps, sets, refs, events, and CSS property
inputs keep their readonly checks.

Other rule settings, and the reason for each:

- `eslint/no-duplicate-imports`: one value import and one `import type` from the same
  module are allowed. Duplicate value imports and duplicate type imports still fail.
- `eslint/no-void`: `void` is allowed as a statement, so `void promise;` marks a promise that
  a synchronous handler does not await, as `typescript/no-floating-promises` requires.
- `eslint/id-length`: `x` and `y` are allowed, because library APIs use them as coordinate
  keys.
- `eslint/one-var` is `never`: a `useMemo` that depends on a `useCallback` of the same
  multi-declarator `const` fails `react/preserve-manual-memoization`.
- `jsx-a11y/prefer-tag-over-role` is off: custom-styled widgets that follow the WAI-ARIA
  patterns cannot use native elements. The other a11y rules still check them.
- `import/no-unassigned-import`: side-effect `register` modules, such as
  `source-map-support/register.js`, and stylesheet imports (`*.css`) are allowed.
- `vitest/valid-title` sets `allowArguments`, so `describe(fn)` satisfies
  `vitest/prefer-describe-function-title`.
- `vitest/prefer-strict-boolean-matchers` is on, so tests use `toBe(true)` and
  `toBe(false)`. The contradicting `prefer-to-be-truthy` and `prefer-to-be-falsy` are off.
- `typescript/require-await` replaces the base `eslint/require-await`.
- `eslint/max-lines-per-function` is off. structlint owns the function length limit: 100 code
  lines for each outermost function, in every language. The oxlint rule is a second, stricter
  limit (50 lines, with blank lines and comments) for the same thing.
- `import/no-default-export` is off for `*.config.{ts,mts,cts,js,mjs,cjs}`, because tools such
  as PostCSS and Vite require a default export.
- Markdown heading checks accept only a top-level YAML `title` as a document title. A nested
  key such as `typography.title` does not replace the heading.
- vulture accepts `@pytest.fixture` as a dynamic entrypoint. Unused locals in fixtures and
  other unused functions are still checked.

## Exception policy and library profiles

A shared exception (a rule that is off, a rule option, or an allow-list entry) is accepted
only when:

- two enabled rules contradict, or one rule duplicates another, or
- a platform or library type or API cannot be changed.

Each exception needs a probe that shows the problem. "The fix is large" is never a reason.

An exception for one library is a library profile: oxlint config entries that repoctl adds
only when the package is in `dependencies`, `devDependencies`, `peerDependencies`, or
`optionalDependencies` of a tracked `package.json`. The profiles are data in
`crates/repoctl/src/tools/configs/oxlint.profiles.json`. A profile can set rules and, for
named files, `overrides`. The generated `.oxlintrc.json`
depends on the dependency set, so run `repoctl fix` after a dependency change. See
[the design](design.md).

## Valid rewrites

Some rule pairs look like a conflict, but valid code exists, so repoctl has no exception for
them. Probes ran with oxlint 1.93.0 and `@types/node`.

- A delayed or event-handler promise call: `setTimeout(async () => {...}, delay)` fails
  `typescript/no-misused-promises` and `typescript/strict-void-return`. Use a synchronous
  callback and mark the promise with `void`, which `eslint/no-void` allows as a statement:
  `setTimeout(() => { void work(); }, delay);`.
- `forwardRef`: an inline `function` expression fails `eslint/prefer-arrow-callback`, and an
  arrow fails `react/display-name` and `react/function-component-definition`. Declare the
  component as a named function with a `ForwardedRef` parameter, then pass it:
  `export const Field = forwardRef(render);`.
- A number with a unit, such as `"-4px"`: `Number.parseFloat(text)` fails
  `unicorn/prefer-number-coercion`, and `Number("-4px")` is `NaN`. Remove the unit before the
  conversion: `Number(text.replace(/px$/v, ""))`.
- A callback-only API, which `promise/avoid-new` rejects:
  `const { promise, resolve } = Promise.withResolvers<Blob | null>();`, then
  `canvas.toBlob(resolve, "image/png")` and `return promise`. For an event, use
  `const args: unknown[] = await once(child, "close");` with `once` from `node:events`.
- `eslint/no-await-in-loop` where order matters: recurse, as in
  `await first(); await inOrder(rest);`. For paged requests, use an async generator that
  calls itself with `yield*`, and read it with `for await`. The rule does not report a
  `for await` loop over such a generator.

- A DOM event, `CSSStyleDeclaration`, or `SVGSVGElement` parameter: `Readonly<T>` fails, but a
  `Pick` of the members that the function uses passes, for example
  `Pick<KeyboardEvent, "key" | "preventDefault">`,
  `Pick<CSSStyleDeclaration, "getPropertyValue">`, or `Pick<SVGSVGElement, "getBBox">`.
  A member of a mutable object type, such as `SVGSVGElement["width"]`, still fails. An
  inferred callback parameter is also checked, so annotate it:
  `target.addEventListener("keydown", (event: Pick<KeyboardEvent, "key">) => {...})`. The
  real event is assignable to the subset.
- A `Date`, `Blob`, `File`, `FormData`, `URLSearchParams`, `ResizeObserver`, `DOMRect`, or
  `Event` parameter: `Readonly<T>`.
- A fake that implements an async interface without a real await: `async` without `await`
  fails `typescript/require-await`, a plain `Promise.resolve(x)` return fails
  `typescript/promise-function-async`, and `async` with `return Promise.resolve(x)` fails
  `unicorn/no-useless-promise-resolve-reject` (also in object literal methods and arrow
  properties). Add a real await: `async find(id) { await Promise.resolve(); return rows.get(id); }`.
  This passes for class methods, object methods, and arrow properties.
- An explicit `undefined` argument for a `string | undefined` parameter: `verify(undefined)`
  fails `unicorn/no-useless-undefined`. Pass a variable: `const missing: string | undefined =
  undefined; verify(missing);` passes. Do not make the parameter optional for this: that
  changes the API.
- "Called exactly once": `toHaveBeenCalledOnce()` fails `vitest/prefer-called-times`, and
  `toHaveBeenCalledTimes(1)` fails `vitest/prefer-called-once`. Use
  `toHaveBeenCalledExactlyOnceWith(...)`, which passes both rules. For a call without
  arguments, write `toHaveBeenCalledExactlyOnceWith()`. `expect(fn.mock.calls).toHaveLength(1)`
  fails `vitest/prefer-to-have-been-called-times`. Both rules stay on.

## Dependency updates

To update the tools in `mise.toml`, and the crates in each `Cargo.toml` and in `Cargo.lock`,
to their latest versions, major versions included, run:

```sh
task deps:update
```

The task also shows the pinned and the latest version of each tool that repoctl installs.
Update the tool table in `crates/repoctl/src/tools/table/` by hand.

Update the action versions in `.github/workflows/ci.yml` and `.github/workflows/release.yml`
by hand. To find each latest release, run
`gh api repos/<owner>/<repo>/releases/latest --jq .tag_name`.

## Release

For a push to `main`, `.github/workflows/release.yml` calls the `ci` workflow, then builds and
publishes the next patch release. A failed CI run does not release. Release runs go one at a
time, so two pushes do not get the same version. GitHub keeps one pending run: a newer push
replaces a pending run, and its release contains the changes of both pushes.

Each release contains macOS (arm64 and x86-64), Linux (arm64 and x86-64), and Windows
(x86-64) binaries, with SHA-256 checksums. Archives are `tar.gz` on Unix and `zip` on
Windows. The release stays a draft until all builds pass.

The release tag points to the checked source commit. The build writes the release version
into the repoctl manifest and lockfile before compilation, so `repoctl --version` matches
the tag. It does not push a version commit. The manifest in Git keeps the initial
development version.

After a release, change the repoctl pin in each project, run `repoctl fix`, and commit the
result.

### Manual release when hosted CI is unavailable

Use a clean worktree of the `main` commit. Authenticate `gh` with write access to the
repository contents. Run the checks, then write the version:

```sh
mise install
mise exec -- task check
git fetch origin main --tags
version=$(bash scripts/release.sh next-version)
sha=$(git rev-parse HEAD)
bash scripts/release.sh set-version "$version"
```

Build and package each target. macOS can build both macOS targets. The Linux targets use
`cargo zigbuild` with glibc 2.28. This needs `cargo-zigbuild` and the Rust standard library
of each target (`rustup target add <target>`):

```sh
for target in aarch64-apple-darwin x86_64-apple-darwin; do
  mise exec -- cargo build --locked --release --package repoctl --target "$target"
done
for target in aarch64-unknown-linux-gnu x86_64-unknown-linux-gnu; do
  mise exec zig@0.14 -- cargo zigbuild --locked --release --package repoctl \
    --target "$target.2.28"
done
for target in aarch64-apple-darwin x86_64-apple-darwin \
  aarch64-unknown-linux-gnu x86_64-unknown-linux-gnu; do
  bash scripts/release.sh package "$version" "$target"
done
```

A manual release has no Windows binary unless you build one on Windows. State the
supported targets in the release notes. Verify all checksums, then publish:

```sh
(cd dist && shasum -a 256 --check ./*.sha256)
gh release create "v$version" dist/* --target "$sha" --title "v$version" \
  --generate-notes --draft
gh release edit "v$version" --draft=false --latest
```

Do not run a manual release while the automatic release job runs. If the upload or the
publication fails, inspect the draft, and finish or delete it before you try again. Do not
replace the assets of a published version. After the release, discard the local version
changes in the manifest and the lockfile.
