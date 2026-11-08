use std::path::Path;

use crate::diagnostic::{Diagnostic, Rule};
use crate::limits::Limits;
use crate::source::Source;

pub(super) fn check(path: &Path, source: &Source<'_>, limits: &Limits, out: &mut Vec<Diagnostic>) {
    let lines = source.lines.len();
    if lines > limits.file_lines {
        out.push(Diagnostic {
            path: path.to_path_buf(),
            line: Some(limits.file_lines + 1),
            rule: Rule::FileLength,
            message: format!("file has {lines} lines (limit {})", limits.file_lines),
        });
    }
}
