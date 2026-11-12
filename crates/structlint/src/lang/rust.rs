use super::{Syntax, no_docstrings};

pub(super) const SYNTAX: Syntax = Syntax {
    functions: &["function_item"],
    closures: &["closure_expression"],
    branches: &[
        "if_expression",
        "match_expression",
        "for_expression",
        "while_expression",
        "loop_expression",
    ],
    ifs: &["if_expression"],
    elses: &["else_clause"],
    flat_branches: &[],
    flat: &["let_chain"],
    jumps: &["break_expression", "continue_expression"],
    logical: &["binary_expression"],
    logical_operators: &["&&", "||"],
    transparent: &["parenthesized_expression"],
    guard_elses: &[("let_declaration", "alternative")],
    comments: &["line_comment", "block_comment"],
    doc_prefixes: &["///", "//!", "/**", "/*!"],
    not_doc_prefixes: &["////", "/***", "/**/"],
    doc_targets: &[],
    suites: &[],
    docstrings: no_docstrings,
};
