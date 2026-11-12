//! The table for TypeScript and JavaScript. The TypeScript grammar extends the
//! JavaScript grammar, so the two have the same node kinds.

use super::{Syntax, no_docstrings};

pub(super) const SYNTAX: Syntax = Syntax {
    functions: &[
        "function_declaration",
        "generator_function_declaration",
        "function_expression",
        "generator_function",
        "arrow_function",
        "method_definition",
    ],
    closures: &[],
    branches: &[
        "if_statement",
        "switch_statement",
        "for_statement",
        "for_in_statement",
        "while_statement",
        "do_statement",
        "catch_clause",
        "ternary_expression",
    ],
    ifs: &["if_statement"],
    elses: &["else_clause"],
    flat_branches: &[],
    flat: &[],
    jumps: &["break_statement", "continue_statement"],
    logical: &["binary_expression"],
    logical_operators: &["&&", "||"],
    transparent: &["parenthesized_expression"],
    guard_elses: &[],
    comments: &["comment"],
    doc_prefixes: &["/**"],
    not_doc_prefixes: &["/***", "/**/"],
    docstrings: no_docstrings,
};
