//! The report: the output of each tool under a header, the tool list, the summary, and
//! the exit status. It has two modes. A terminal gets a list that updates in place. Any
//! other output gets plain text with no escape codes.

mod live;
mod render;
mod status;
#[cfg(test)]
mod tests;

use std::io::{self, IsTerminal, Write};

use crate::run::{Event, Outcome, RunResult};
use crate::select::Selection;
use live::Live;

pub(crate) use status::Status;

/// A destination of the report.
pub(crate) trait Output: Write {
    /// True when the destination is a terminal that handles escape codes.
    fn is_terminal(&self) -> bool {
        false
    }
}

impl Output for Vec<u8> {}

impl Output for io::StdoutLock<'_> {
    fn is_terminal(&self) -> bool {
        io::stdout().is_terminal() && std::env::var_os("TERM").is_none_or(|term| term != "dumb")
    }
}

/// Prints the report while the jobs run.
pub(crate) struct Reporter<'a, W: Output> {
    out: &'a mut W,
    selections: &'a [Selection<'a>],
    has_problems: bool,
    /// None in plain mode.
    live: Option<Live<'a>>,
    /// The first write error. Events after it print nothing.
    error: Option<io::Error>,
}

impl<'a, W: Output> Reporter<'a, W> {
    /// Prints the problems of repoctl. `totals` is the number of jobs of each selection.
    pub(crate) fn new(
        out: &'a mut W,
        problems: &[String],
        selections: &'a [Selection<'a>],
        totals: &[usize],
    ) -> io::Result<Self> {
        if !problems.is_empty() {
            writeln!(out, "== repoctl")?;
            for problem in problems {
                writeln!(out, "{problem}")?;
            }
        }
        let mut live = (out.is_terminal() && (!selections.is_empty() || !problems.is_empty()))
            .then(|| Live::new(selections, totals, !problems.is_empty()));
        if let Some(live) = &mut live {
            live.draw(out)?;
        }
        Ok(Self {
            out,
            selections,
            has_problems: !problems.is_empty(),
            live,
            error: None,
        })
    }

    /// Reports an event of the engine.
    pub(crate) fn event(&mut self, event: Event<'_>) {
        if self.error.is_none()
            && let Err(error) = self.handle(&event)
        {
            self.error = Some(error);
        }
    }

    fn handle(&mut self, event: &Event<'_>) -> io::Result<()> {
        match &mut self.live {
            Some(live) => live.handle(self.out, event),
            None => match event {
                Event::Finished {
                    selection,
                    detail,
                    outcome,
                } => print_run(
                    self.out,
                    self.selections[*selection].tool.name,
                    detail,
                    outcome,
                ),
                Event::Started { .. } | Event::Tick => Ok(()),
            },
        }
    }

    /// Prints the summary. Returns true when a tool or repoctl failed. `results` must be
    /// in the order of the tool table.
    pub(crate) fn finish(self, results: &[RunResult]) -> io::Result<bool> {
        if let Some(error) = self.error {
            return Err(error);
        }
        let mut failed = self.has_problems;
        for (index, selection) in self.selections.iter().enumerate() {
            let passed = results
                .iter()
                .filter(|result| result.selection == index)
                .all(|result| result.outcome.passed);
            failed |= !passed;
            if self.live.is_none() {
                let word = if passed { "passed" } else { "failed" };
                writeln!(self.out, "{}: {word}", selection.tool.name)?;
            }
        }
        match self.live {
            Some(live) => live.finish(self.out)?,
            None if self.has_problems => writeln!(self.out, "repoctl: failed")?,
            None => {}
        }
        Ok(failed)
    }
}

/// Prints one run under its header. A run that passes and prints nothing has no header.
fn print_run(out: &mut impl Write, name: &str, detail: &str, outcome: &Outcome) -> io::Result<()> {
    if outcome.passed && outcome.stdout.is_empty() && outcome.stderr.is_empty() {
        return Ok(());
    }
    writeln!(out, "== {name} ({detail})")?;
    for text in [&outcome.stdout, &outcome.stderr] {
        out.write_all(text)?;
        if text.last().is_some_and(|last| *last != b'\n') {
            writeln!(out)?;
        }
    }
    Ok(())
}
