use tree_sitter::Node;

use super::Syntax;

pub(super) const SYNTAX: Syntax = Syntax {
    functions: &["function_definition"],
    closures: &["lambda"],
    branches: &[
        "if_statement",
        "for_statement",
        "while_statement",
        "except_clause",
        "match_statement",
        "conditional_expression",
    ],
    ifs: &["if_statement"],
    elses: &["else_clause"],
    flat_branches: &["elif_clause"],
    flat: &["if_clause"],
    jumps: &[],
    logical: &["boolean_operator"],
    logical_operators: &["and", "or"],
    transparent: &["parenthesized_expression"],
    guard_elses: &[],
    comments: &["comment"],
    doc_prefixes: &[],
    not_doc_prefixes: &[],
    doc_targets: &[],
    directive_prefixes: &[],
    doc_adjacent: false,
    suites: &[],
    docstrings,
};

/// Finds the docstrings of modules, classes, and functions.
fn docstrings<'t>(node: Node<'t>, found: &mut Vec<Node<'t>>) {
    let body = match node.kind() {
        "module" => Some(node),
        "class_definition" | "function_definition" => node.child_by_field_name("body"),
        _ => None,
    };
    if let Some(docstring) = body.and_then(first_docstring) {
        found.push(docstring);
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        docstrings(child, found);
    }
}

fn first_docstring(body: Node<'_>) -> Option<Node<'_>> {
    let mut cursor = body.walk();
    let first = body
        .named_children(&mut cursor)
        .find(|child| child.kind() != "comment")?;
    if first.kind() != "expression_statement" {
        return None;
    }
    let value = first.named_child(0)?;
    matches!(value.kind(), "string" | "concatenated_string").then_some(first)
}
