use std::collections::BTreeSet;
use std::path::Path;

use crate::diagnostic::{Diagnostic, Rule};
use crate::limits::Limits;
use crate::source::{Comment, Source};

/// Checks comment block sizes and the width of each line that has a comment.
pub(super) fn check(path: &Path, source: &Source<'_>, limits: &Limits, out: &mut Vec<Diagnostic>) {
    for doc in [false, true] {
        let (rule, limit, label) = if doc {
            (
                Rule::DocCommentBlock,
                limits.doc_comment_lines,
                "doc comment",
            )
        } else {
            (Rule::CommentBlock, limits.comment_lines, "comment")
        };
        let kind = source.comments.iter().filter(|comment| comment.doc == doc);
        for (start_row, lines) in blocks(kind) {
            if lines > limit {
                out.push(Diagnostic {
                    path: path.to_path_buf(),
                    line: Some(start_row + 1),
                    rule,
                    message: format!("{label} block has {lines} lines (limit {limit})"),
                });
            }
        }
    }
    let rows: BTreeSet<usize> = source
        .comments
        .iter()
        .flat_map(|comment| comment.start_row..=comment.end_row)
        .collect();
    for row in rows {
        let width = source.lines.get(row).map_or(0, |line| line.chars().count());
        if width > limits.comment_width {
            out.push(Diagnostic {
                path: path.to_path_buf(),
                line: Some(row + 1),
                rule: Rule::CommentWidth,
                message: format!(
                    "line with a comment has {width} characters (limit {})",
                    limits.comment_width
                ),
            });
        }
    }
}

/// Groups comments on adjacent rows. Returns the first row and line count of each.
fn blocks<'c>(comments: impl Iterator<Item = &'c Comment>) -> Vec<(usize, usize)> {
    let mut result: Vec<(usize, usize)> = Vec::new();
    let mut last_end: Option<usize> = None;
    for comment in comments {
        match (result.last_mut(), last_end) {
            (Some((start, lines)), Some(end)) if comment.start_row <= end + 1 => {
                let new_end = end.max(comment.end_row);
                *lines = new_end - *start + 1;
                last_end = Some(new_end);
            }
            _ => {
                result.push((comment.start_row, comment.end_row - comment.start_row + 1));
                last_end = Some(comment.end_row);
            }
        }
    }
    result
}
