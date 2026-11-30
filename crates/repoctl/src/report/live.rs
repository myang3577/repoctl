//! The terminal mode: the tool list that updates in place.

use std::io::{self, Write};
use std::time::{Duration, Instant};

use super::print_run;
use super::render::{Row, State, View, render};
use crate::run::Event;
use crate::select::Selection;
use crate::tools::Scope;

/// What the display knows about one tool.
struct Progress {
    total: usize,
    done: usize,
    failed: bool,
    /// The time of the first start.
    since: Option<Instant>,
    /// The time from the first start to the last finish.
    elapsed: Option<Duration>,
    /// The output blocks of the finished jobs. They print when the last job finishes.
    blocks: Vec<u8>,
}

pub(super) struct Live<'a> {
    selections: &'a [Selection<'a>],
    tools: Vec<Progress>,
    repoctl_failed: bool,
    begin: Instant,
    frame: usize,
    /// The number of lines of the list on the screen.
    drawn: usize,
    color: bool,
    width: usize,
}

impl<'a> Live<'a> {
    pub(super) fn new(
        selections: &'a [Selection<'a>],
        totals: &[usize],
        repoctl_failed: bool,
    ) -> Self {
        let tools = totals
            .iter()
            .map(|total| Progress {
                total: *total,
                done: 0,
                failed: false,
                since: None,
                // A tool with no job has nothing to wait for.
                elapsed: (*total == 0).then_some(Duration::ZERO),
                blocks: Vec::new(),
            })
            .collect();
        Self {
            selections,
            tools,
            repoctl_failed,
            begin: Instant::now(),
            frame: 0,
            drawn: 0,
            color: std::env::var_os("NO_COLOR").is_none_or(|value| value.is_empty()),
            width: std::env::var("COLUMNS")
                .ok()
                .and_then(|columns| columns.parse().ok())
                .unwrap_or(80),
        }
    }

    pub(super) fn draw(&mut self, out: &mut impl Write) -> io::Result<()> {
        self.paint(out, &[], None)
    }

    /// Draws the list one last time, with the run time.
    pub(super) fn finish(mut self, out: &mut impl Write) -> io::Result<()> {
        let time = self.begin.elapsed();
        self.paint(out, &[], Some(time))
    }

    pub(super) fn handle(&mut self, out: &mut impl Write, event: &Event<'_>) -> io::Result<()> {
        let now = Instant::now();
        let mut blocks = Vec::new();
        match event {
            Event::Started { selection } => {
                self.tools[*selection].since.get_or_insert(now);
            }
            Event::Finished {
                selection,
                detail,
                outcome,
            } => {
                let name = self.selections[*selection].tool.name;
                let tool = &mut self.tools[*selection];
                tool.done += 1;
                tool.failed |= !outcome.passed;
                print_run(&mut tool.blocks, name, detail, outcome)?;
                if tool.done == tool.total {
                    tool.elapsed = Some(now - tool.since.unwrap_or(now));
                    blocks = std::mem::take(&mut tool.blocks);
                }
            }
            Event::Tick => self.frame += 1,
        }
        self.paint(out, &blocks, None)
    }

    /// Replaces the list on the screen with `blocks` and a new list below them.
    fn paint(
        &mut self,
        out: &mut impl Write,
        blocks: &[u8],
        finished_in: Option<Duration>,
    ) -> io::Result<()> {
        let mut text = Vec::new();
        if self.drawn > 0 {
            write!(text, "\x1b[{}A\r\x1b[J", self.drawn)?;
        }
        if !blocks.is_empty() {
            text.extend_from_slice(blocks);
            if self.color {
                text.extend_from_slice(b"\x1b[0m");
            }
        }
        let lines = render(&self.view(finished_in));
        for line in &lines {
            writeln!(text, "{line}")?;
        }
        self.drawn = lines.len();
        out.write_all(&text)?;
        out.flush()
    }

    fn view(&self, finished_in: Option<Duration>) -> View<'a> {
        let now = Instant::now();
        let rows = self
            .selections
            .iter()
            .zip(&self.tools)
            .map(|(selection, tool)| {
                let state = match (tool.elapsed, tool.since) {
                    (Some(time), _) if tool.failed => State::Failed(time),
                    (Some(time), _) => State::Passed(time),
                    (None, Some(since)) => State::Running(now - since),
                    (None, None) => State::Waiting,
                };
                Row {
                    name: selection.tool.name,
                    state,
                    done: tool.done,
                    total: tool.total,
                    unit: match selection.tool.scope {
                        Scope::Directory { .. } => "dirs",
                        Scope::Repository => "scans",
                        _ => "batches",
                    },
                }
            })
            .collect();
        View {
            rows,
            repoctl_failed: self.repoctl_failed,
            frame: self.frame,
            color: self.color,
            width: self.width,
            finished_in,
        }
    }
}
