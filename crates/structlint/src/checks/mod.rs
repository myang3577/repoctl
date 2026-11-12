pub(crate) mod complexity;
pub(crate) mod directory_size;

mod comments;
mod file_length;
mod functions;

use std::path::Path;

use tree_sitter::Node;

use crate::diagnostic::{Diagnostic, Rule};
use crate::limits::Limits;
use crate::source::Source;

/// Runs every per-file check. A file with a syntax error gets only a parse error,
/// because the other checks cannot trust a broken tree.
pub(crate) fn check_file(
    path: &Path,
    source: &Source<'_>,
    limits: &Limits,
    out: &mut Vec<Diagnostic>,
) {
    if let Some(error) = first_error(source.tree.root_node()) {
        out.push(Diagnostic {
            path: path.to_path_buf(),
            line: Some(error.start_position().row + 1),
            rule: Rule::ParseError,
            message: "syntax that the parser cannot read".to_owned(),
        });
        return;
    }
    file_length::check(path, source, limits, out);
    comments::check(path, source, limits, out);
    functions::check(path, source, limits, out);
}

fn first_error(node: Node<'_>) -> Option<Node<'_>> {
    if !node.has_error() {
        return None;
    }
    if node.is_error() || node.is_missing() {
        return Some(node);
    }
    let mut cursor = node.walk();
    let children: Vec<Node<'_>> = node.children(&mut cursor).collect();
    children.into_iter().find_map(first_error).or(Some(node))
}
