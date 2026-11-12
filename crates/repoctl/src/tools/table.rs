use super::{BuiltIn, CONFIG, Config, Source, Tool};

/// All tools, in the order of the output and of `fix`.
pub(crate) const TOOLS: &[Tool] = &[
    Tool {
        name: "structlint",
        source: Source::BuiltIn(BuiltIn::Structlint),
        globs: &[
            "**/*.rs", "**/*.py", "**/*.pyi", "**/*.js", "**/*.mjs", "**/*.cjs", "**/*.jsx",
            "**/*.ts", "**/*.mts", "**/*.cts", "**/*.tsx",
        ],
        check: &[],
        fix: None,
        config: None,
        others: &[],
        rule_keys: &[],
    },
    Tool {
        name: "ruff",
        source: Source::Managed {
            package: "ruff",
            version: "0.17.4",
        },
        globs: &["**/*.py", "**/*.pyi"],
        check: &["ruff", "check", "--no-fix", CONFIG],
        fix: Some(&["ruff", "check", "--fix", CONFIG]),
        config: Some(Config {
            content: include_str!("configs/ruff.toml"),
            path: "ruff.toml",
            flag: "--config",
        }),
        others: &["ruff.toml", ".ruff.toml", "pyproject.toml:tool.ruff"],
        rule_keys: &[
            "lint.flake8-tidy-imports.banned-api",
            "lint.flake8-import-conventions.banned-from",
        ],
    },
];
