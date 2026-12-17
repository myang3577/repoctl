# repoctl

One command for all checks of a repository: formatters, linters, type checkers, dead
code, dependencies, secrets, and structure. repoctl finds the languages of the files,
selects the tools, installs them at pinned versions, and runs them with one shared set
of strict settings.

Languages: Rust, TypeScript and JavaScript, Python, Go, Markdown, CSS, JSON, YAML, GitHub
Actions, TOML, and HTML. The checks of each language are in
[`languages.rs`](crates/repoctl/src/tools/languages.rs).

To add repoctl to an existing repository with an agent, paste this text into the agent:

```text
Onboard this repository to repoctl. Read and follow
https://github.com/myang3577/repoctl/blob/main/docs/onboarding.md.
Work through all steps without waiting for me. When the guide says to
ask the owner, record the item with file:line and the reason, continue
with the other work, and give me all open items together before PR 4.
```

```mermaid
flowchart TD
    A[Git files] --> B[Select tools by language]
    B --> C[Write generated configs]
    C --> D[Run each tool]
    D --> E[One report and exit status]
```

## Install

Pin an exact [release](https://github.com/myang3577/repoctl/releases) in the `mise.toml`
of the project:

```toml
[tools]
"github:myang3577/repoctl" = "<version>"
```

Use an exact pin, not `latest`. With `latest`, two machines can run different releases,
and `repoctl fix` on one machine undoes the generated configs of the other.

Install the project dependencies first, because tsc and knip need `node_modules`, and ty
and deptry need `.venv` and `uv.lock`. Then run:

```sh
mise install
repoctl fix
repoctl hook install
```

Commit the generated config files. `repoctl check` fails when one of them is missing or
changed. To upgrade, change the pin, run `repoctl fix`, and commit the result.

## Reference

Apart from the [onboarding guide](docs/onboarding.md), the binary and the source are the
reference.

| Question                                        | Where                                                 |
| ----------------------------------------------- | ----------------------------------------------------- |
| Commands, `repoctl.toml` tables, exit status    | `repoctl --help`                                      |
| Tools and checks for each language of a project | `repoctl tools`, in the project                       |
| All tools and their pinned versions             | `repoctl tools --all`                                 |
| `repoctl.toml` keys                             | The error for a wrong key lists the allowed keys      |
| How each tool is selected and run, and why      | [`tools/table/`](crates/repoctl/src/tools/table/)     |
| The shared settings of each tool, and why       | [`tools/configs/`](crates/repoctl/src/tools/configs/) |
| Library profiles of oxlint                      | `oxlint.profiles.json` in `tools/configs/`            |
| structlint limits and the fix for each rule     | [`structlint/src/`](crates/structlint/src/), `help:`  |
| Work on repoctl itself                          | [`AGENTS.md`](AGENTS.md) and `task --list`            |
