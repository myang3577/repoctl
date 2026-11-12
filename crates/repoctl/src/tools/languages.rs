//! The language table: for each language, the tool or the reason for each category.

use std::path::PathBuf;

use globset::{Glob, GlobSet, GlobSetBuilder};

use crate::error::{Fatal, Result};

/// One language and its coverage.
pub(crate) struct Language {
    pub(crate) name: &'static str,
    /// The files of the language, such as "**/*.rs".
    pub(crate) globs: &'static [&'static str],
    pub(crate) format: Coverage,
    pub(crate) lint: Coverage,
    pub(crate) type_check: Coverage,
    pub(crate) dead_code: Coverage,
    pub(crate) unused_dependencies: Coverage,
    pub(crate) dependency_audit: Coverage,
    pub(crate) structure: Coverage,
}

/// How a language is covered in one category of checks.
pub(crate) enum Coverage {
    /// The names of entries in the tool table. Each category has at least one name.
    Tools(&'static [&'static str]),
    /// The category does not apply, such as type checks for Markdown.
    NotApplicable { reason: &'static str },
}

impl Language {
    /// The categories of the language with their names, in a fixed order.
    pub(crate) fn categories(&self) -> [(&'static str, &Coverage); 7] {
        [
            ("format", &self.format),
            ("lint", &self.lint),
            ("type check", &self.type_check),
            ("dead code", &self.dead_code),
            ("unused dependencies", &self.unused_dependencies),
            ("dependency audit", &self.dependency_audit),
            ("structure", &self.structure),
        ]
    }
}

const NOT_MARKDOWN: &str = "Markdown has no code";

const fn not_applicable(reason: &'static str) -> Coverage {
    Coverage::NotApplicable { reason }
}

/// All languages that repoctl covers.
pub(crate) const LANGUAGES: &[Language] = &[
    Language {
        name: "Rust",
        globs: &["**/*.rs"],
        format: Coverage::Tools(&["rustfmt"]),
        lint: Coverage::Tools(&["clippy"]),
        type_check: Coverage::Tools(&["clippy"]),
        dead_code: Coverage::Tools(&["clippy"]),
        unused_dependencies: Coverage::Tools(&["cargo-machete"]),
        dependency_audit: Coverage::Tools(&["osv-scanner"]),
        structure: Coverage::Tools(&["structlint"]),
    },
    Language {
        name: "TypeScript and JavaScript",
        globs: &[
            "**/*.ts", "**/*.mts", "**/*.cts", "**/*.tsx", "**/*.js", "**/*.mjs", "**/*.cjs",
            "**/*.jsx",
        ],
        format: Coverage::Tools(&["oxfmt"]),
        lint: Coverage::Tools(&["oxlint"]),
        type_check: Coverage::Tools(&["tsc"]),
        dead_code: Coverage::Tools(&["knip"]),
        unused_dependencies: Coverage::Tools(&["knip"]),
        dependency_audit: Coverage::Tools(&["osv-scanner"]),
        structure: Coverage::Tools(&["structlint"]),
    },
    Language {
        name: "Go",
        globs: &["**/*.go"],
        format: Coverage::Tools(&["gofmt"]),
        lint: Coverage::Tools(&["golangci-lint"]),
        type_check: Coverage::Tools(&["go-vet"]),
        dead_code: Coverage::Tools(&["golangci-lint", "deadcode"]),
        unused_dependencies: Coverage::Tools(&["go-mod-tidy"]),
        dependency_audit: Coverage::Tools(&["osv-scanner"]),
        structure: Coverage::Tools(&["structlint"]),
    },
    Language {
        name: "Python",
        globs: &["**/*.py", "**/*.pyi"],
        format: Coverage::Tools(&["ruff-format"]),
        lint: Coverage::Tools(&["ruff"]),
        type_check: Coverage::Tools(&["ty"]),
        dead_code: Coverage::Tools(&["vulture"]),
        unused_dependencies: Coverage::Tools(&["deptry"]),
        dependency_audit: Coverage::Tools(&["osv-scanner"]),
        structure: Coverage::Tools(&["structlint"]),
    },
    Language {
        name: "Markdown",
        globs: &["**/*.md"],
        format: Coverage::Tools(&["oxfmt"]),
        lint: Coverage::Tools(&["markdownlint-cli2"]),
        type_check: not_applicable(NOT_MARKDOWN),
        dead_code: not_applicable(NOT_MARKDOWN),
        unused_dependencies: not_applicable("Markdown has no dependencies"),
        dependency_audit: not_applicable("Markdown has no dependencies"),
        structure: not_applicable("structlint checks source code only"),
    },
];

/// Files that are not source code. A language does not need to cover them.
const NOT_SOURCE: &[&str] = &[
    "**/*.{lock,txt,toml,yml,yaml,json,jsonc,png,jpg,jpeg,gif,svg,ico,webp,pdf,csv}",
    "**/{.gitignore,.gitattributes,.editorconfig,.npmrc,.python-version,.node-version}",
    "**/{go.mod,go.sum,go.work,go.work.sum}",
    "**/LICENSE",
    "**/LICENSE-*",
];

fn set(globs: &[&str]) -> Result<GlobSet> {
    let invalid = |error: globset::Error| Fatal::one(format!("invalid language glob: {error}"));
    let mut builder = GlobSetBuilder::new();
    for glob in globs {
        builder.add(Glob::new(glob).map_err(invalid)?);
    }
    builder.build().map_err(invalid)
}

/// The languages that have at least one file in `files`, in the order of the table.
pub(crate) fn detected(files: &[PathBuf]) -> Result<Vec<&'static Language>> {
    let mut found = Vec::new();
    for language in LANGUAGES {
        let globs = set(language.globs)?;
        if files.iter().any(|file| globs.is_match(file)) {
            found.push(language);
        }
    }
    Ok(found)
}

/// Stops with an error that lists each file that no language covers and that is not
/// in the list of files that are not source code.
pub(crate) fn check_covered(languages: &[Language], files: &[PathBuf]) -> Result<()> {
    let globs: Vec<&str> = languages
        .iter()
        .flat_map(|language| language.globs.iter().copied())
        .chain(NOT_SOURCE.iter().copied())
        .collect();
    let covered = set(&globs)?;
    let mut problems: Vec<String> = files
        .iter()
        .filter(|file| !covered.is_match(file))
        .map(|file| format!("  {}", file.display()))
        .collect();
    if problems.is_empty() {
        return Ok(());
    }
    problems.insert(
        0,
        "no language of repoctl covers these files, so no tool checks them:".to_owned(),
    );
    problems.push(
        "Add the language to repoctl, or mark the files as generated or vendored in \
         `.gitattributes`."
            .to_owned(),
    );
    Err(Fatal(problems))
}
