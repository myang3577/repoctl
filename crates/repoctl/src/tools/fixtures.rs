//! Test-only tool values, so that a test names only what it changes.

use super::{BuiltIn, Condition, Config, ConfigPass, Layout, Scope, Source, Tool};

/// A tool that runs in process, with no globs, no commands, and no config.
pub(crate) const BASE: Tool = Tool {
    name: "demo",
    allow: None,
    source: Source::BuiltIn(BuiltIn::Structlint),
    globs: &[],
    setup: &[],
    optional_paths: &[],
    layouts: &[],
    excludes: &[],
    scope: Scope::Files,
    prefix: "",
    fails_on_output: false,
    check: &[],
    fix: None,
    config: None,
    others: &[],
    rule_keys: &[],
    extension: None,
    project_check: None,
};

/// A tool that mise installs.
pub(crate) const MANAGED_SOURCE: Source = Source::Managed {
    package: "demo-package",
    version: "1.2.3",
    runtime: &[],
};

/// A config file at `demo.toml` that the tool gets with `--config`.
pub(crate) const fn config(content: &'static str) -> Config {
    Config {
        content,
        path: "demo.toml",
        pass: ConfigPass::Flag("--config"),
    }
}

/// The layout rules of the Go dead code tool.
pub(crate) const GO_LAYOUTS: &[Layout] = &[
    Layout {
        when: Condition::GoMainPackage,
        args: &["./..."],
    },
    Layout {
        when: Condition::GoTestFile,
        args: &["-test", "./..."],
    },
];
