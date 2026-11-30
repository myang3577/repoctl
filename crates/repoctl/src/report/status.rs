use std::io;

use super::Output;
use crate::run::Event;
use crate::select::Selection;

/// Erases the line and puts the cursor at its start.
const CLEAR_LINE: &str = "\r\x1b[2K";

/// The status line of `fix`: the tool that runs now. It prints nothing unless the
/// output is a terminal.
pub(crate) struct Status<'a, W: Output> {
    out: &'a mut W,
    live: bool,
    names: Vec<&'static str>,
    /// The first write error. Events after it print nothing.
    error: Option<io::Error>,
}

impl<'a, W: Output> Status<'a, W> {
    pub(crate) fn new(out: &'a mut W, selections: &[Selection<'_>]) -> Self {
        Self {
            live: out.is_terminal(),
            names: selections
                .iter()
                .map(|selection| selection.tool.name)
                .collect(),
            out,
            error: None,
        }
    }

    pub(crate) fn event(&mut self, event: Event<'_>) {
        if let Event::Started { selection } = event
            && self.live
            && self.error.is_none()
        {
            let line = format!("{CLEAR_LINE}fixing: {}", self.names[selection]);
            self.error = self
                .out
                .write_all(line.as_bytes())
                .and_then(|()| self.out.flush())
                .err();
        }
    }

    /// Clears the status line.
    pub(crate) fn finish(mut self) -> io::Result<()> {
        self.live = false;
        if let Some(error) = self.error.take() {
            return Err(error);
        }
        if self.out.is_terminal() {
            self.out.write_all(CLEAR_LINE.as_bytes())?;
            self.out.flush()?;
        }
        Ok(())
    }
}

impl<W: Output> Drop for Status<'_, W> {
    fn drop(&mut self) {
        if self.live && self.error.is_none() {
            let _ = self.out.write_all(CLEAR_LINE.as_bytes());
            let _ = self.out.flush();
        }
    }
}
