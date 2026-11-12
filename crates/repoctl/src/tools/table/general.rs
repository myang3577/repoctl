use super::markdown::NODE;
use crate::tools::{BuiltIn, CONFIG, Config, ConfigPass, Extension, Scope, Source, Tool};

pub(super) const OSV_SCANNER: Tool = Tool {
    name: "osv-scanner",
    source: Source::Managed {
        package: "osv-scanner",
        version: "2.7.1",
        runtime: &[],
    },
    globs: &[
        "**/Cargo.lock",
        "**/uv.lock",
        "**/package-lock.json",
        "**/pnpm-lock.yaml",
        "**/bun.lock",
    ],
    scope: Scope::Files,
    prefix: "",
    check: &["osv-scanner", "scan", "source", CONFIG],
    fix: None,
    config: Some(Config {
        content: include_str!("../configs/osv-scanner.repoctl.toml"),
        path: "osv-scanner.toml",
        pass: ConfigPass::Flag("--config"),
    }),
    others: &["osv-scanner.toml"],
    rule_keys: &[],
    extension: None,
    project_check: None,
    fails_on_output: false,
    setup: &[],
};

pub(super) const STRUCTLINT: Tool = Tool {
    name: "structlint",
    source: Source::BuiltIn(BuiltIn::Structlint),
    globs: &[
        "**/*.rs", "**/*.py", "**/*.pyi", "**/*.js", "**/*.mjs", "**/*.cjs", "**/*.jsx", "**/*.ts",
        "**/*.mts", "**/*.cts", "**/*.tsx",
    ],
    scope: Scope::Files,
    prefix: "",
    check: &[],
    fix: None,
    config: None,
    others: &[],
    rule_keys: &[],
    extension: None,
    project_check: None,
    fails_on_output: false,
    setup: &[],
};

pub(super) const TYPOS: Tool = Tool {
    name: "typos",
    source: Source::Managed {
        package: "typos",
        version: "1.52.2",
        runtime: &[],
    },
    globs: &["**/*"],
    scope: Scope::Files,
    prefix: "",
    check: &[
        "typos",
        "--isolated",
        "--color",
        "never",
        "--force-exclude",
        CONFIG,
    ],
    fix: Some(&["typos", "--isolated", "--write-changes", CONFIG]),
    config: Some(Config {
        content: include_str!("../configs/typos.repoctl.toml"),
        path: "typos.toml",
        pass: ConfigPass::Flag("--config"),
    }),
    others: &[
        "typos.toml",
        "_typos.toml",
        ".typos.toml",
        "Cargo.toml:package.metadata.typos",
        "Cargo.toml:workspace.metadata.typos",
        "pyproject.toml:tool.typos",
    ],
    rule_keys: &[],
    extension: Some(Extension::Words),
    project_check: None,
    fails_on_output: false,
    setup: &[],
};

pub(super) const GITLEAKS: Tool = Tool {
    name: "gitleaks",
    source: Source::Managed {
        package: "gitleaks",
        version: "8.30.1",
        runtime: &[],
    },
    globs: &["**/*"],
    scope: Scope::EachFile,
    prefix: "",
    check: &[
        "gitleaks",
        "dir",
        "--no-banner",
        "--no-color",
        "--verbose",
        "--log-level",
        "warn",
        "--redact",
        CONFIG,
    ],
    fix: None,
    config: Some(Config {
        content: include_str!("../configs/gitleaks.repoctl.toml"),
        path: ".gitleaks.toml",
        pass: ConfigPass::Flag("--config"),
    }),
    others: &[".gitleaks.toml", ".gitleaksignore"],
    rule_keys: &[],
    extension: None,
    project_check: None,
    fails_on_output: false,
    setup: &[],
};

pub(super) const JSCPD: Tool = Tool {
    name: "jscpd",
    source: Source::Managed {
        package: "npm:jscpd",
        version: "5.4.3",
        runtime: &[NODE],
    },
    globs: &[
        "**/*.rs", "**/*.py", "**/*.pyi", "**/*.ts", "**/*.mts", "**/*.cts", "**/*.tsx", "**/*.js",
        "**/*.mjs", "**/*.cjs", "**/*.jsx",
    ],
    scope: Scope::Whole,
    prefix: "",
    check: &["jscpd", "--no-colors", CONFIG],
    fix: None,
    config: Some(Config {
        content: include_str!("../configs/jscpd.json"),
        path: ".jscpd.json",
        pass: ConfigPass::Flag("--config"),
    }),
    others: &[".jscpd.json", "package.json:jscpd"],
    rule_keys: &[],
    extension: None,
    project_check: None,
    fails_on_output: false,
    setup: &[],
};

pub(super) const LYCHEE: Tool = Tool {
    name: "lychee",
    source: Source::Managed {
        package: "lychee",
        version: "0.24.2",
        runtime: &[],
    },
    globs: &["**/*.md"],
    scope: Scope::Files,
    prefix: "",
    check: &["lychee", "--no-progress", CONFIG],
    fix: None,
    config: Some(Config {
        content: include_str!("../configs/lychee.repoctl.toml"),
        path: "lychee.toml",
        pass: ConfigPass::Flag("--config"),
    }),
    others: &["lychee.toml"],
    rule_keys: &[],
    extension: None,
    project_check: None,
    fails_on_output: false,
    setup: &[],
};
