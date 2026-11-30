use crate::tools::{Scope, Source, Tool};

/// tombi checks each file against its JSON schema: the built-in schemas, such as the one of
/// `Cargo.toml`, and the `SchemaStore` catalog, which it downloads and caches for 24 hours.
/// `--quiet` removes the summary line, which tombi prints also when all files pass.
pub(super) const TOMBI: Tool = Tool {
    name: "tombi",
    allow: None,
    source: Source::Managed {
        package: "aqua:tombi-toml/tombi",
        version: "1.11.3",
        runtime: &[],
    },
    globs: &["**/*.toml"],
    excludes: &[],
    scope: Scope::Files,
    prefix: "",
    check: &["tombi", "lint", "--quiet", "--error-on-warnings"],
    fix: None,
    config: None,
    others: &["tombi.toml", ".tombi.toml", "pyproject.toml:tool.tombi"],
    rule_keys: &[],
    extension: None,
    project_check: None,
    fails_on_output: false,
    setup: &[],
    optional_paths: &[],
    layouts: &[],
};
