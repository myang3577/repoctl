use std::path::Path;

use crate::diagnostic::{Diagnostic, Rule};
use crate::limits::Limits;
use crate::source::Source;

/// Checks length and cognitive complexity of each outermost function.
pub(super) fn check(path: &Path, source: &Source<'_>, limits: &Limits, out: &mut Vec<Diagnostic>) {
    for function in source.measure_functions() {
        let name = &function.name;
        if function.code_lines > limits.function_lines {
            out.push(Diagnostic {
                path: path.to_path_buf(),
                line: Some(function.line),
                rule: Rule::FunctionLength,
                message: format!(
                    "function `{name}` has {} code lines (limit {})",
                    function.code_lines, limits.function_lines
                ),
            });
        }
        if function.complexity > limits.cognitive_complexity {
            out.push(Diagnostic {
                path: path.to_path_buf(),
                line: Some(function.line),
                rule: Rule::CognitiveComplexity,
                message: format!(
                    "function `{name}` has cognitive complexity {} (limit {})",
                    function.complexity, limits.cognitive_complexity
                ),
            });
        }
    }
}
