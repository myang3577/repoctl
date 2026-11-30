use std::io::{self, Write};
use std::time::Duration;

use crate::run::{Event, Outcome, RunResult};
use crate::select::Selection;
use crate::tools::Tool;
use crate::tools::fixtures::BASE;

use super::render::{Row, State, View, render};
use super::{Output, Reporter};

const fn tool(name: &'static str) -> Tool {
    Tool { name, ..BASE }
}

const FIRST: Tool = tool("first");
const SECOND: Tool = tool("second");

fn selections() -> Vec<Selection<'static>> {
    [&FIRST, &SECOND]
        .into_iter()
        .map(|tool| Selection {
            tool,
            files: Vec::new(),
            matched: Vec::new(),
            directories: Vec::new(),
            arguments: Vec::new(),
        })
        .collect()
}

fn result(selection: usize, passed: bool, stdout: &str, stderr: &str) -> RunResult {
    RunResult {
        selection,
        outcome: Outcome {
            passed,
            stdout: stdout.as_bytes().to_vec(),
            stderr: stderr.as_bytes().to_vec(),
        },
    }
}

/// The jobs of each selection, from the results.
fn totals(results: &[RunResult]) -> Vec<usize> {
    (0..2)
        .map(|index| results.iter().filter(|r| r.selection == index).count())
        .collect()
}

fn finished(result: &RunResult) -> Event<'_> {
    Event::Finished {
        selection: result.selection,
        detail: "2 files",
        outcome: &result.outcome,
    }
}

/// The report of `results` in plain mode. The jobs finish in the order of `results`.
fn printed(problems: &[&str], results: &[RunResult]) -> (bool, String) {
    let problems: Vec<String> = problems.iter().map(|p| (*p).to_owned()).collect();
    let selections = selections();
    let mut out = Vec::new();
    let failed = reported(&mut out, &problems, &selections, results).unwrap_or(false);
    (failed, String::from_utf8_lossy(&out).into_owned())
}

fn reported<'a, W: Output>(
    out: &'a mut W,
    problems: &[String],
    selections: &'a [Selection<'a>],
    results: &[RunResult],
) -> io::Result<bool> {
    let mut reporter = Reporter::new(out, problems, selections, &totals(results))?;
    for result in results {
        reporter.event(Event::Started {
            selection: result.selection,
        });
        reporter.event(finished(result));
        reporter.event(Event::Tick);
    }
    reporter.finish(results)
}

#[test]
fn passing_tools_without_output_have_no_header() {
    let (failed, text) = printed(&[], &[result(0, true, "", ""), result(1, true, "", "")]);
    assert!(!failed);
    assert_eq!(text, "first: passed\nsecond: passed\n");
}

#[test]
fn a_failed_tool_prints_its_output_under_a_header() {
    let (failed, text) = printed(
        &[],
        &[result(0, true, "", ""), result(1, false, "out\n", "err\n")],
    );
    assert!(failed);
    assert_eq!(
        text,
        "== second (2 files)\nout\nerr\nfirst: passed\nsecond: failed\n"
    );
}

#[test]
fn a_failed_tool_without_output_has_a_header() {
    let (failed, text) = printed(&[], &[result(0, false, "", ""), result(1, true, "", "")]);
    assert!(failed);
    assert_eq!(text, "== first (2 files)\nfirst: failed\nsecond: passed\n");
}

#[test]
fn a_passed_tool_with_output_has_a_header() {
    let (failed, text) = printed(&[], &[result(0, true, "note", ""), result(1, true, "", "")]);
    assert!(!failed);
    assert_eq!(
        text,
        "== first (2 files)\nnote\nfirst: passed\nsecond: passed\n"
    );
}

#[test]
fn a_tool_fails_when_one_of_its_runs_fails() {
    let (failed, text) = printed(
        &[],
        &[
            result(0, true, "", ""),
            result(0, false, "", ""),
            result(1, true, "", ""),
        ],
    );
    assert!(failed);
    assert!(text.contains("first: failed\nsecond: passed\n"));
}

#[test]
fn problems_of_repoctl_come_first_and_fail_the_run() {
    let (failed, text) = printed(
        &["ruff.toml is missing"],
        &[result(0, true, "", ""), result(1, true, "", "")],
    );
    assert!(failed);
    assert_eq!(
        text,
        "== repoctl\nruff.toml is missing\nfirst: passed\nsecond: passed\nrepoctl: failed\n"
    );
}

#[test]
fn output_blocks_print_in_finish_order_and_the_summary_in_table_order() {
    let (failed, text) = printed(
        &[],
        &[result(1, false, "two\n", ""), result(0, false, "one\n", "")],
    );
    assert!(failed);
    assert_eq!(
        text,
        "== second (2 files)\ntwo\n== first (2 files)\none\nfirst: failed\nsecond: failed\n"
    );
}

struct Terminal(Vec<u8>);

impl Write for Terminal {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Output for Terminal {
    fn is_terminal(&self) -> bool {
        true
    }
}

fn terminal_text(terminal: &Terminal) -> String {
    String::from_utf8_lossy(&terminal.0).into_owned()
}

#[test]
fn a_terminal_prints_the_blocks_of_a_tool_when_its_last_job_finishes() -> io::Result<()> {
    let selections = selections();
    let results = [
        result(0, false, "bad\n", ""),
        result(0, true, "", ""),
        result(1, true, "", ""),
    ];
    let mut terminal = Terminal(Vec::new());
    let problems = ["drift".to_owned()];
    let mut reporter = Reporter::new(&mut terminal, &problems, &selections, &[2, 1])?;
    reporter.event(finished(&results[0]));
    let before = terminal_text(reporter.out);
    assert!(before.starts_with("== repoctl\ndrift\n"));
    assert!(!before.contains("== first"));
    reporter.event(finished(&results[1]));
    reporter.event(finished(&results[2]));
    let failed = reporter.finish(&results)?;
    let text = terminal_text(&terminal);
    assert!(failed);
    assert_eq!(text.matches("== first (2 files)\nbad\n").count(), 1);
    assert!(text.contains("\x1b[J"));
    assert!(!text.contains("first: failed"));
    assert!(text.contains("1 passed, 2 failed in "));
    Ok(())
}

fn row(name: &str, state: State, done: usize, total: usize) -> Row<'_> {
    Row {
        name,
        state,
        done,
        total,
        unit: "dirs",
    }
}

fn view(rows: Vec<Row<'_>>, finished_in: Option<Duration>) -> View<'_> {
    View {
        rows,
        repoctl_failed: false,
        frame: 0,
        color: false,
        width: 80,
        finished_in,
    }
}

const fn secs(tenths: u64) -> Duration {
    Duration::from_millis(tenths * 100)
}

#[test]
fn the_list_shows_each_state() {
    let lines = render(&view(
        vec![
            row("oxfmt", State::Passed(secs(4)), 1, 1),
            row("oxlint", State::Failed(secs(61)), 1, 1),
            row("tsc", State::Running(secs(82)), 2, 3),
            row("knip", State::Running(secs(50)), 0, 1),
            row("lychee", State::Waiting, 0, 1),
        ],
        None,
    ));
    assert_eq!(
        lines,
        [
            "  ✓ oxfmt   0.4s",
            "  ✗ oxlint  6.1s",
            "  ⠋ tsc     8.2s  (2 of 3 dirs)",
            "  ⠋ knip    5.0s",
            "  · lychee  waiting",
            "",
            "  1 passed, 1 failed, 2 running, 1 waiting",
        ]
    );
}

#[test]
fn the_last_line_has_the_run_time_and_the_spinner_turns() {
    let mut view = view(vec![row("a", State::Passed(secs(3)), 1, 1)], Some(secs(93)));
    view.frame = 1;
    view.repoctl_failed = true;
    assert_eq!(
        render(&view).last().map(String::as_str),
        Some("  1 passed, 1 failed in 9.3s")
    );
    view.rows = vec![row("a", State::Running(secs(3)), 0, 1)];
    view.finished_in = None;
    assert!(render(&view)[0].starts_with("  ⠙ a"));
}

#[test]
fn color_wraps_a_line_and_the_width_cuts_it() {
    let mut view = view(vec![row("a", State::Failed(secs(3)), 1, 1)], None);
    view.color = true;
    assert_eq!(render(&view)[0], "\x1b[31m  ✗ a  0.3s\x1b[0m");
    view.color = false;
    view.width = 6;
    assert_eq!(render(&view)[0], "  ✗ a ");
    assert_eq!(render(&view).last().map(String::as_str), Some("  0 pa"));
}

#[test]
fn status_shows_active_tool_and_clears_on_finish_or_drop() -> io::Result<()> {
    let list = selections();
    let mut out = Terminal(Vec::new());
    let mut status = super::Status::new(&mut out, &list);
    status.event(Event::Started { selection: 0 });
    status.event(Event::Tick);
    status.event(Event::Started { selection: 1 });
    status.finish()?;
    let text = String::from_utf8_lossy(&out.0);
    assert!(text.contains("fixing: first"), "{text}");
    assert!(text.contains("fixing: second"), "{text}");
    assert!(text.ends_with("\r\x1b[2K"), "{text}");

    let mut dropped = Terminal(Vec::new());
    {
        let mut status = super::Status::new(&mut dropped, &list);
        status.event(Event::Started { selection: 0 });
    }
    assert!(
        String::from_utf8_lossy(&dropped.0).ends_with("\r\x1b[2K"),
        "dropping Status should clear the line"
    );

    let mut plain = Vec::new();
    let mut status = super::Status::new(&mut plain, &list);
    status.event(Event::Started { selection: 0 });
    status.finish()?;
    assert_eq!(plain, Vec::<u8>::new());
    Ok(())
}
