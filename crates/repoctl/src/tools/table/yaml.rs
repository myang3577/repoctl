use super::shared::UV;
use crate::tools::{
    CONFIG, Config, ConfigPass, LOCK_FILES, Package, Scope, Source, Tool, WORKFLOWS,
};

/// The latest `ShellCheck` on the day of the work. actionlint runs it on the `run` scripts of a
/// workflow when it is on `PATH`.
const SHELLCHECK: Package = Package {
    name: "aqua:koalaman/shellcheck",
    version: "0.11.0",
};

pub(super) const YAMLLINT: Tool = Tool {
    name: "yamllint",
    allow: None,
    source: Source::Managed {
        package: "pipx:yamllint",
        version: "1.38.0",
        runtime: &[UV],
    },
    globs: &[
        "**/*.yml",
        "**/*.yaml",
        ".github/workflows/*.yml",
        ".github/workflows/*.yaml",
    ],
    excludes: LOCK_FILES,
    scope: Scope::Files,
    prefix: "",
    // `--format standard` keeps output identical in terminals and GitHub Actions (default
    // `auto` switches to GitHub workflow commands when `GITHUB_ACTIONS=true`).
    check: &["yamllint", "--strict", "--format", "standard", CONFIG],
    fix: None,
    config: Some(Config {
        content: include_str!("../configs/yamllint.repoctl.yml"),
        path: ".yamllint.yml",
        pass: ConfigPass::Flag("--config-file"),
    }),
    others: &[".yamllint", ".yamllint.yaml", ".yamllint.yml"],
    rule_keys: &[],
    extension: None,
    project_check: None,
    fails_on_output: false,
    setup: &[],
    optional_paths: &[],
    layouts: &[],
};

/// `-pyflakes=` turns off the check of `python` scripts, so that the result does not depend
/// on a pyflakes on `PATH`.
pub(super) const ACTIONLINT: Tool = Tool {
    name: "actionlint",
    allow: None,
    source: Source::Managed {
        package: "aqua:rhysd/actionlint",
        version: "1.7.12",
        runtime: &[SHELLCHECK],
    },
    globs: WORKFLOWS,
    excludes: &[],
    scope: Scope::Files,
    prefix: "",
    check: &["actionlint", "-no-color", "-pyflakes="],
    fix: None,
    config: None,
    others: &["actionlint.yaml", "actionlint.yml"],
    rule_keys: &[],
    extension: None,
    project_check: None,
    fails_on_output: false,
    setup: &[],
    optional_paths: &[],
    layouts: &[],
};

/// `--config` loads only the generated file, and `--no-ignores` turns off the ignore comments,
/// so a project cannot hide a finding. `--offline` gives the same result on each machine, with
/// or without a GitHub token. The `github` format prints nothing when there is no finding.
pub(super) const ZIZMOR: Tool = Tool {
    name: "zizmor",
    allow: None,
    source: Source::Managed {
        package: "aqua:zizmorcore/zizmor",
        version: "1.33.1",
        runtime: &[],
    },
    globs: &[
        ".github/workflows/*.yml",
        ".github/workflows/*.yaml",
        "**/action.yml",
        "**/action.yaml",
        ".github/dependabot.yml",
        ".github/dependabot.yaml",
    ],
    excludes: &[],
    scope: Scope::Files,
    prefix: "",
    check: &[
        "zizmor",
        "--offline",
        "--quiet",
        "--format=github",
        "--persona=pedantic",
        "--no-ignores",
        CONFIG,
    ],
    fix: Some(&[
        "zizmor",
        "--offline",
        "--quiet",
        "--format=github",
        "--persona=pedantic",
        "--no-ignores",
        "--fix=safe",
        CONFIG,
    ]),
    config: Some(Config {
        content: include_str!("../configs/zizmor.repoctl.yml"),
        path: "zizmor.yml",
        pass: ConfigPass::Flag("--config"),
    }),
    others: &["zizmor.yml", "zizmor.yaml"],
    rule_keys: &[],
    extension: None,
    project_check: None,
    fails_on_output: false,
    setup: &[],
    optional_paths: &[],
    layouts: &[],
};
