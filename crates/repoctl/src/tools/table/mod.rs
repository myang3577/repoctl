//! The entries of the tool table, in files by content.

mod general;
mod markdown;
mod python;
mod rust;
mod typescript;

use super::Tool;

/// All tools, in the order of the output and of `fix`. Formatters come before linters.
pub(crate) const TOOLS: &[Tool] = &[
    rust::RUSTFMT,
    markdown::OXFMT,
    python::RUFF_FORMAT,
    rust::CLIPPY,
    typescript::OXLINT,
    rust::CARGO_MACHETE,
    rust::CARGO_DENY,
    general::OSV_SCANNER,
    typescript::TSC,
    typescript::KNIP,
    markdown::MARKDOWNLINT,
    python::RUFF,
    python::TY,
    python::VULTURE,
    python::DEPTRY,
    general::STRUCTLINT,
    general::TYPOS,
    general::GITLEAKS,
    general::JSCPD,
    general::LYCHEE,
];
