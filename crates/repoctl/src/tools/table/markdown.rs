use crate::tools::{CONFIG, Config, ConfigPass, Package, Scope, Source, Tool};

/// The latest Node release on the day of the work. mise runs the `npm:` tools with it.
pub(super) const NODE: Package = Package {
    name: "node",
    version: "26.13.1",
};

pub(super) const OXFMT: Tool = Tool {
    name: "oxfmt",
    allow: None,
    source: Source::Managed {
        package: "aqua:oxc-project/oxc/oxfmt",
        version: "0.78.0",
        runtime: &[],
    },
    globs: &[
        "**/*.md", "**/*.js", "**/*.mjs", "**/*.cjs", "**/*.jsx", "**/*.ts", "**/*.mts",
        "**/*.cts", "**/*.tsx",
    ],
    scope: Scope::Files,
    prefix: "",
    check: &["oxfmt", "--check", CONFIG],
    fix: Some(&["oxfmt", "--write", CONFIG]),
    config: Some(Config {
        content: include_str!("../configs/oxfmt.jsonc"),
        path: ".oxfmtrc.jsonc",
        pass: ConfigPass::Flag("--config"),
    }),
    others: &[
        ".oxfmtrc.json",
        ".oxfmtrc.jsonc",
        "oxfmt.config.ts",
        "oxfmt.config.mts",
        ".prettierignore",
    ],
    rule_keys: &[],
    extension: None,
    project_check: None,
    fails_on_output: false,
    setup: &[],
    optional_paths: &[],
    layouts: &[],
};

pub(super) const MARKDOWNLINT: Tool = Tool {
    name: "markdownlint-cli2",
    allow: None,
    source: Source::Managed {
        package: "npm:markdownlint-cli2",
        version: "0.24.0",
        runtime: &[NODE],
    },
    globs: &["**/*.md"],
    scope: Scope::Files,
    prefix: ":",
    check: &["markdownlint-cli2", CONFIG],
    fix: Some(&["markdownlint-cli2", "--fix", CONFIG]),
    config: Some(Config {
        content: include_str!("../configs/markdownlint-cli2.jsonc"),
        path: ".markdownlint-cli2.jsonc",
        pass: ConfigPass::Flag("--config"),
    }),
    others: &[
        ".markdownlint-cli2.jsonc",
        ".markdownlint-cli2.yaml",
        ".markdownlint-cli2.cjs",
        ".markdownlint-cli2.mjs",
        ".markdownlint.jsonc",
        ".markdownlint.json",
        ".markdownlint.yaml",
        ".markdownlint.yml",
        ".markdownlint.cjs",
        ".markdownlint.mjs",
        "package.json:markdownlint-cli2",
    ],
    rule_keys: &[],
    extension: None,
    project_check: None,
    fails_on_output: false,
    setup: &[],
    optional_paths: &[],
    layouts: &[],
};
