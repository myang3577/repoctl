//! Language detection and the syntax tables that drive every check.
//!
//! To add a language, add a grammar, a table module, and a `Language` variant.

mod go;
mod python;
mod rust;
mod typescript;

use std::path::Path;

use tree_sitter::Node;

/// File extensions supported by `structlint`.
pub(crate) const EXTENSIONS: &[&str] = &[
    "rs", "go", "py", "pyi", "js", "mjs", "cjs", "jsx", "ts", "mts", "cts", "tsx",
];

/// A supported language, chosen by file extension.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Language {
    Rust,
    Go,
    Python,
    JavaScript,
    TypeScript,
    Tsx,
}

impl Language {
    pub(crate) fn from_path(path: &Path) -> Option<Self> {
        match path.extension()?.to_str()? {
            "rs" => Some(Self::Rust),
            "go" => Some(Self::Go),
            "py" | "pyi" => Some(Self::Python),
            "js" | "mjs" | "cjs" | "jsx" => Some(Self::JavaScript),
            "ts" | "mts" | "cts" => Some(Self::TypeScript),
            "tsx" => Some(Self::Tsx),
            _ => None,
        }
    }

    pub(crate) fn grammar(self) -> tree_sitter::Language {
        match self {
            Self::Rust => tree_sitter_rust::LANGUAGE.into(),
            Self::Go => tree_sitter_go::LANGUAGE.into(),
            Self::Python => tree_sitter_python::LANGUAGE.into(),
            Self::JavaScript => tree_sitter_javascript::LANGUAGE.into(),
            Self::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            Self::Tsx => tree_sitter_typescript::LANGUAGE_TSX.into(),
        }
    }

    pub(crate) fn syntax(self) -> &'static Syntax {
        match self {
            Self::Rust => &rust::SYNTAX,
            Self::Go => &go::SYNTAX,
            Self::Python => &python::SYNTAX,
            Self::JavaScript | Self::TypeScript | Self::Tsx => &typescript::SYNTAX,
        }
    }
}

type Kinds = &'static [&'static str];

/// Node kinds of one grammar, grouped by how the checks treat them.
pub(crate) struct Syntax {
    /// Named functions and methods. Length and complexity are measured on these.
    pub(crate) functions: Kinds,
    /// Closures and lambdas. They add nesting but are measured with their parent.
    pub(crate) closures: Kinds,
    /// Branches that add 1 plus the nesting level: `if`, loops, `match`, `catch`.
    pub(crate) branches: Kinds,
    /// `if` kinds. An `if` directly inside an `else` is an `else if`.
    pub(crate) ifs: Kinds,
    /// `else` clauses. They add 1 unless they only wrap an `else if`.
    pub(crate) elses: Kinds,
    /// Branches that add 1 with no nesting increment, such as Python `elif`.
    pub(crate) flat_branches: Kinds,
    /// Kinds that add 1 and do not nest: comprehension `if` clauses and Rust let chains.
    pub(crate) flat: Kinds,
    /// `break` and `continue`. They add 1 only with a label.
    pub(crate) jumps: Kinds,
    /// Binary expression kinds that can hold a logical operator.
    pub(crate) logical: Kinds,
    /// Logical operators. Each run of the same operator adds 1.
    pub(crate) logical_operators: Kinds,
    /// Kinds that do not end a run of logical operators.
    pub(crate) transparent: Kinds,
    /// (parent kind, field) pairs of `else` blocks that are not `else` clauses.
    pub(crate) guard_elses: &'static [(&'static str, &'static str)],
    /// Comment kinds.
    pub(crate) comments: Kinds,
    /// Comment prefixes that mark a doc comment.
    pub(crate) doc_prefixes: Kinds,
    /// Comment prefixes that look like doc comments but are not.
    pub(crate) not_doc_prefixes: Kinds,
    /// Kinds that a doc comment can document. A comment with a doc prefix that is not
    /// directly before one of these is a normal comment. Empty if position has no effect.
    pub(crate) doc_targets: Kinds,
    /// Comment prefixes of directives. A directive is not a comment: it is not counted
    /// in a block and it has no width limit.
    pub(crate) directive_prefixes: Kinds,
    /// A doc comment must end on the row before its target, and the first comment in
    /// a file has no special position.
    pub(crate) doc_adjacent: bool,
    /// Names of test suite calls, such as `describe`. Their callbacks are not functions.
    pub(crate) suites: Kinds,
    /// Finds string literals that act as doc comments.
    pub(crate) docstrings: for<'t> fn(Node<'t>, &mut Vec<Node<'t>>),
}

impl Syntax {
    pub(crate) fn is_doc_comment(&self, text: &str) -> bool {
        let starts = |prefixes: Kinds| prefixes.iter().any(|prefix| text.starts_with(prefix));
        starts(self.doc_prefixes) && !starts(self.not_doc_prefixes)
    }
}

/// The `docstrings` value for languages without docstrings.
pub(crate) fn no_docstrings(_: Node<'_>, _: &mut Vec<Node<'_>>) {}
