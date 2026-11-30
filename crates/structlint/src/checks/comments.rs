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
    check_widths(path, source, limits, out);
}

fn check_widths(path: &Path, source: &Source<'_>, limits: &Limits, out: &mut Vec<Diagnostic>) {
    let mut next_row = 0;
    for comment in &source.comments {
        let start = comment.start_row.max(next_row);
        for row in start..=comment.end_row {
            let line = source.lines.get(row).copied().unwrap_or_default();
            let width = line.chars().count();
            if width > limits.comment_width && !ends_with_url(line, limits.comment_width) {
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
        next_row = next_row.max(comment.end_row + 1);
    }
}

/// Returns whether the line ends with a URL that starts within `limit`. A URL cannot
/// wrap, so no edit can make such a line shorter than the URL.
fn ends_with_url(line: &str, limit: usize) -> bool {
    let line = line.trim_end();
    let Some(last) = line.split_whitespace().next_back() else {
        return false;
    };
    let start = line.chars().count() - last.chars().count();
    last.contains("://") && start < limit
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
