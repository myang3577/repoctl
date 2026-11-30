pub(crate) mod complexity;
pub(crate) mod directory_size;

mod comments;
mod file_length;
mod functions;

use std::path::Path;

use tree_sitter::{Node, TreeCursor};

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
    let root = source.tree.root_node();
    if root.has_error()
        && let Some(error) = first_error(&mut root.walk())
    {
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

fn first_error<'t>(cursor: &mut TreeCursor<'t>) -> Option<Node<'t>> {
    let node = cursor.node();
    if !node.has_error() {
        return None;
    }
    if node.is_error() || node.is_missing() {
        return Some(node);
    }
    if cursor.goto_first_child() {
        loop {
            if let Some(found) = first_error(cursor) {
                cursor.goto_parent();
                return Some(found);
            }
            if !cursor.goto_next_sibling() {
                break;
            }
        }
        cursor.goto_parent();
    }
    Some(node)
}
