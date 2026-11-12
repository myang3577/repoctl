use crate::tools::{CONFIG, Config, ConfigPass, Scope, Source, Tool};

pub(super) const RUFF: Tool = Tool {
    name: "ruff",
    source: Source::Managed {
        package: "ruff",
        version: "0.17.4",
        runtime: &[],
    },
    globs: &["**/*.py", "**/*.pyi"],
    scope: Scope::Files,
    prefix: "",
    check: &["ruff", "check", "--no-fix", CONFIG],
    fix: Some(&["ruff", "check", "--fix", CONFIG]),
    config: Some(Config {
        content: include_str!("../configs/ruff.repoctl.toml"),
        path: "ruff.toml",
        pass: ConfigPass::Flag("--config"),
    }),
    others: &["ruff.toml", ".ruff.toml", "pyproject.toml:tool.ruff"],
    rule_keys: &[
        "lint.flake8-tidy-imports.banned-api",
        "lint.flake8-import-conventions.banned-from",
    ],
    extension: None,
    project_check: None,
    fails_on_output: false,
    setup: &[],
};
