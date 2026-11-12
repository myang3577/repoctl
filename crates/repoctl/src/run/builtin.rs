use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::Outcome;
use crate::tools::BuiltIn;

/// Runs a built-in tool. It prints the same text as the `structlint` binary, into the
/// captured stdout. An error of the tool is a failure of the tool, not of repoctl.
pub(crate) fn run(tool: BuiltIn, root: &Path, files: &[PathBuf], all_files: &[PathBuf]) -> Outcome {
    match tool {
        BuiltIn::Structlint => structlint(root, files, all_files),
    }
}

fn structlint(root: &Path, files: &[PathBuf], all_files: &[PathBuf]) -> Outcome {
    let (passed, text) = match structlint::check_files(root, files, all_files) {
        Ok(diagnostics) if diagnostics.is_empty() => (true, String::new()),
        Ok(diagnostics) => {
            let mut lines: Vec<String> = diagnostics.iter().map(ToString::to_string).collect();
            let rules: BTreeSet<_> = diagnostics
                .iter()
                .map(|diagnostic| diagnostic.rule)
                .collect();
            lines.extend(
                rules
                    .iter()
                    .map(|rule| format!("help: {rule}: {}", rule.help())),
            );
            lines.push(format!("structlint: {} problems", diagnostics.len()));
            (false, lines.join("\n") + "\n")
        }
        Err(error) => (false, format!("structlint: {error}\n")),
    };
    Outcome {
        passed,
        stdout: text.into_bytes(),
        stderr: Vec::new(),
    }
}
