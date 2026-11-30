use super::markdown::NODE;
use crate::tools::{CONFIG, Config, ConfigPass, Scope, Source, Tool};

pub(super) const HTML_VALIDATE: Tool = Tool {
    name: "html-validate",
    allow: None,
    source: Source::Managed {
        package: "npm:html-validate",
        version: "11.23.0",
        runtime: &[NODE],
    },
    globs: &["**/*.html"],
    excludes: &[],
    scope: Scope::Files,
    prefix: "",
    check: &["html-validate", "--max-warnings=0", CONFIG],
    fix: None,
    config: Some(Config {
        content: include_str!("../configs/htmlvalidate.json"),
        path: ".htmlvalidate.json",
        pass: ConfigPass::Flag("--config"),
    }),
    others: &[
        ".htmlvalidate.json",
        ".htmlvalidate.js",
        ".htmlvalidate.cjs",
        ".htmlvalidate.mjs",
    ],
    rule_keys: &[],
    extension: None,
    project_check: None,
    fails_on_output: false,
    setup: &[],
    optional_paths: &[],
    layouts: &[],
};
