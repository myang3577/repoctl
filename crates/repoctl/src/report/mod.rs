//! The report: headers, native output, the summary, and the exit status.

#[cfg(test)]
mod tests;

use std::io::{self, Write};

use crate::run::RunResult;
use crate::select::Selection;

/// Prints the problems of repoctl, the output of each run under a header, and the
/// summary. Returns true when a tool or repoctl failed. `results` must be in the
/// order of the tool table.
pub(crate) fn print(
    out: &mut impl Write,
    problems: &[String],
    selections: &[Selection<'_>],
    results: &[RunResult],
) -> io::Result<bool> {
    if !problems.is_empty() {
        writeln!(out, "== repoctl")?;
        for problem in problems {
            writeln!(out, "{problem}")?;
        }
    }
    for result in results {
        print_run(out, selections[result.selection].tool.name, result)?;
    }
    let mut failed = !problems.is_empty();
    for (index, selection) in selections.iter().enumerate() {
        let passed = results
            .iter()
            .filter(|result| result.selection == index)
            .all(|result| result.outcome.passed);
        failed |= !passed;
        let word = if passed { "passed" } else { "failed" };
        writeln!(out, "{}: {word}", selection.tool.name)?;
    }
    if !problems.is_empty() {
        writeln!(out, "repoctl: failed")?;
    }
    Ok(failed)
}

/// Prints one run under its header. A run that passes and prints nothing has no header.
fn print_run(out: &mut impl Write, name: &str, result: &RunResult) -> io::Result<()> {
    let outcome = &result.outcome;
    if outcome.passed && outcome.stdout.is_empty() && outcome.stderr.is_empty() {
        return Ok(());
    }
    writeln!(out, "== {name} ({})", result.detail)?;
    for text in [&outcome.stdout, &outcome.stderr] {
        out.write_all(text)?;
        if text.last().is_some_and(|last| *last != b'\n') {
            writeln!(out)?;
        }
    }
    Ok(())
}
