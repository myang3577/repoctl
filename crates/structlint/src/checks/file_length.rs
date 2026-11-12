use std::path::Path;

use crate::diagnostic::{Diagnostic, Rule};
use crate::limits::Limits;
use crate::source::Source;

pub(super) fn check(path: &Path, source: &Source<'_>, limits: &Limits, out: &mut Vec<Diagnostic>) {
    let Some(first_extra) = source.code_row_numbers().nth(limits.file_lines) else {
        return;
    };
    let lines = source.code_row_numbers().count();
    out.push(Diagnostic {
        path: path.to_path_buf(),
        line: Some(first_extra + 1),
        rule: Rule::FileLength,
        message: format!("file has {lines} code lines (limit {})", limits.file_lines),
    });
}
