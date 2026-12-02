# Onboarding an existing repository

These are the steps for an agent that adds repoctl to an existing repository. The work is a
stack of pull requests. Each pull request has one purpose, so that a reviewer can see that
behavior does not change.

```mermaid
flowchart TD
    P[Step 0: inventory and baseline] --> A[PR 1: add repoctl, remove old tools]
    A --> B[PR 2: fix source, tests unchanged]
    B --> C[PR 3: fix tests]
    C --> D[PR 4: enforce repoctl]
```

## Rules for all steps

1. Do not change behavior: the same output, API contracts, data, request order, and error
   messages.
2. Do not add suppression comments, such as `oxlint-disable`, `noqa`, `#[allow]`, or
   `@ts-expect-error`. Do not skip tests. Do not lower coverage thresholds.
3. Do not edit generated config files. `repoctl fix` overwrites them. Put project
   exceptions in `repoctl.toml`, each with a reason. For one rule in one file, use
   `[[allow]]` (`tool`, `rule`, `path`, `reason`; today for oxlint). It is the narrow
   alternative to `[[skip]]`, which drops the whole file from a tool. For a package that
   deptry reports and that the project needs, use `[[allow]]` with `package`. Suppression
   comments stay forbidden.
4. Do not run generators that change binary assets.
5. Do not decide these items yourself. Record each one with `file:line` and the reason,
   continue with the other work, and give all open items to the owner before PR 4:
   - two enabled rules make valid code impossible
   - a rule is wrong for a platform or library API that the project cannot change
   - a fix needs a change to a public contract or a test
   - an old tool checks something that repoctl does not check
6. A shared exception follows the
   [exception policy](development.md#exception-policy-and-library-profiles). An exception
   for one library becomes a library profile in repoctl, not a project setting.

## Step 0: inventory and baseline

Do this before PR 1. It makes no pull request in the project.

1. List the old tools: formatters, linters, type checkers, hooks, CI lint jobs, and custom
   check scripts. For each tool and each custom rule, find the repoctl check that replaces
   it. See [Languages and tools](../README.md#languages-and-tools).
2. If repoctl has no replacement for a check, record it as an open item. Keep the old tool
   until the owner decides. The owner can add the check to repoctl and make a release.
3. Record a baseline on the default branch:
   - the test counts and the coverage of each suite
   - the build output, such as the bundle file list or the infrastructure templates
     (for example, `cdk synth`)
4. Scan the full history for secrets one time, because repoctl scans only new commits. Use the
   `.gitleaks.toml` that `repoctl fix` writes (do not commit it in step 0), and run
   `mise exec gitleaks@<version> -- gitleaks git --config .gitleaks.toml --redact`
   (use the version in `repoctl tools --all`). Fix each finding, or add it to
   `.gitleaksignore`, before PR 4.

## PR 1: add repoctl and remove the old tools

repoctl is installed but not enforced. The CI job and the pre-commit hook come in PR 4.

1. Pin the exact repoctl release in `mise.toml`. Pin the project toolchain that repoctl
   needs, such as Node, Rust, Go, or uv. See [Install](../README.md#install).
2. Add `* text=auto eol=lf` to `.gitattributes`. Mark generated and vendored files as
   `linguist-generated` or `linguist-vendored`, so that repoctl does not check them.
3. Remove the old tools: their config files, package dependencies, scripts, task entries,
   hooks, and CI lint jobs. Keep the CI jobs for tests and builds, and the old tools that
   step 0 kept.
4. Run `repoctl fix`. Commit the generated config files.
5. Put the formatter output and the safe automatic fixes in a separate commit, or in a
   separate pull request if the diff is large. This diff is mechanical. Run the tests after
   it: they must pass with no change to a test assertion.
6. Update the project docs and agent instructions (`AGENTS.md`, `CLAUDE.md`, and the
   README) to use `repoctl check` and `repoctl fix`.
7. Run `repoctl check` and count the findings of each tool. Put the counts in the
   description, so that the owner can see the size of PR 2 and PR 3.

## PR 2: fix the source code, tests unchanged

1. Fix the repoctl findings in the source code only. Do not edit test files.
2. All tests must pass with no change. This proves that behavior did not change.
3. If a fix needs a test change, for example a changed return value or a renamed prop, do
   not put it in this pull request. Put it in a separate pull request that lists each
   intended contract change, and get the owner's approval.
4. For a large repository, split this step into one pull request for each directory.

## PR 3: fix the test code

1. Fix the repoctl findings in tests, fixtures, and test helpers.
2. Keep every assertion. You can split a long test into smaller tests, but each original
   assertion must still exist.
3. Do not skip or delete tests, and do not lower coverage thresholds.

## PR 4: enforce repoctl

1. Give all open items to the owner, and apply the decisions.
2. `repoctl check` passes with no findings.
3. Add a CI job that runs `repoctl check`. The job must fetch the default branch (for
   example `actions/checkout` with `fetch-depth: 0`) and then set `origin/HEAD` to it, so
   that gitleaks can scan the commits of the branch. `actions/checkout` does not create
   `origin/HEAD`, and without it gitleaks scans all commits. Use
   `git remote set-head origin "$DEFAULT_BRANCH"`, with `DEFAULT_BRANCH` set from
   `${{ github.event.repository.default_branch }}` in `env`. Do not use `--auto`: it asks
   the remote, and that fails in a private repository when the checkout has
   `persist-credentials: false`, as the zizmor audit `artipacked` asks.

   ```yaml
   - uses: actions/checkout@<sha> # <version>
     with:
       fetch-depth: 0
       persist-credentials: false
   - name: Set the default branch of origin
     env:
       DEFAULT_BRANCH: ${{ github.event.repository.default_branch }}
     run: git remote set-head origin "$DEFAULT_BRANCH"
   ```

4. Add `repoctl hook install` to the setup task of the project, such as `task install`.
5. Run `repoctl fix` a second time. It must change no file.
6. Compare with the baseline of step 0: the same test counts or more, the same coverage or
   higher, and the same build output, except for changes that the owner approved.

## Pull request stack

- Base each pull request on the branch of the one before it.
- Merge the pull requests in order. After a merge, change the base of the next pull request
  to the default branch.
- In each pull request description, state the checks that ran and their results, and the
  findings that remain.
