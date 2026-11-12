# Prior art

This document compares tools that run many linters and formatters. It records how each
tool detects languages, installs tools, and shares settings across repositories.

## Comparison

| Tool       | Detection                                                                                   | Install                                                        | Shared settings                                  |
| ---------- | ------------------------------------------------------------------------------------------- | -------------------------------------------------------------- | ------------------------------------------------ |
| Trunk      | `trunk init` scans files and writes `trunk.yaml`. A linter can turn on when its files exist | Pinned versions in an isolated cache                           | A public plugin repository, pinned by tag or SHA |
| qlty       | `qlty init` turns on plugins from the languages and config files that it finds              | Each plugin declares a runtime and a package                   | No mechanism found                               |
| MegaLinter | Runs the linters whose files exist                                                          | Docker images. A flavor holds one language set                 | Not covered                                      |
| hk         | Each step has a file glob. A step with no match is skipped                                  | None. It runs tools from the environment, usually through mise | A Pkl package with `amends`                      |
| prek       | File patterns of each hook                                                                  | Installs toolchains when they are needed                       | Not covered                                      |

The common pattern is: detect at setup, write a pinned list in the project, and
install that list. repoctl differs in two ways. It detects at each run, so the
project keeps no list. It installs each tool only when the tool runs.

## Sources

- [Trunk CLI](https://docs.trunk.io/references/cli/getting-started)
- [Trunk plugins](https://docs.trunk.io/references/cli/configuration/plugins)
- [qlty plugins](https://docs.qlty.sh/cli/concepts/plugins)
- [MegaLinter](https://github.com/oxsecurity/megalinter)
- [hk configuration](https://hk.jdx.dev/configuration.html)
- [prek](https://prek.j178.dev/)
- [mise troubleshooting](https://mise.jdx.dev/troubleshooting.html)
