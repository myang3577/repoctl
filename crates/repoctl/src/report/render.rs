//! The tool list of the terminal view, as text. It depends only on its input.

use std::time::Duration;

const SPINNER: [char; 10] = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];
const RESET: &str = "\x1b[0m";
const GREEN: &str = "\x1b[32m";
const RED: &str = "\x1b[31m";
const DIM: &str = "\x1b[2m";

/// The state of one tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum State {
    Waiting,
    /// The time since the first job started.
    Running(Duration),
    /// The time from the first start to the last finish.
    Passed(Duration),
    Failed(Duration),
}

/// One line of the list.
pub(super) struct Row<'a> {
    pub(super) name: &'a str,
    pub(super) state: State,
    /// The finished jobs, the jobs, and the name of one job, such as `dirs`.
    pub(super) done: usize,
    pub(super) total: usize,
    pub(super) unit: &'static str,
}

/// Everything that the list shows.
pub(super) struct View<'a> {
    pub(super) rows: Vec<Row<'a>>,
    /// Problems of repoctl count as one failure in the totals.
    pub(super) repoctl_failed: bool,
    /// Selects the spinner character.
    pub(super) frame: usize,
    pub(super) color: bool,
    pub(super) width: usize,
    /// The run time, when the run is over. It replaces the live counts.
    pub(super) finished_in: Option<Duration>,
}

/// The lines of the list, a blank line, and the counts. The lines have no line break.
pub(super) fn render(view: &View<'_>) -> Vec<String> {
    let name_width = view.rows.iter().map(|row| row.name.chars().count()).max();
    let mut lines: Vec<String> = view
        .rows
        .iter()
        .map(|row| row_line(view, row, name_width.unwrap_or(0)))
        .collect();
    lines.push(String::new());
    lines.push(counts(view));
    lines
}

fn row_line(view: &View<'_>, row: &Row<'_>, name_width: usize) -> String {
    let (symbol, color, detail) = match row.state {
        State::Waiting => ('·', DIM, "waiting".to_owned()),
        State::Running(time) => {
            let spinner = SPINNER[view.frame % SPINNER.len()];
            let progress = if row.total > 1 {
                format!("  ({} of {} {})", row.done, row.total, row.unit)
            } else {
                String::new()
            };
            (spinner, "", format!("{}{progress}", seconds(time)))
        }
        State::Passed(time) => ('✓', GREEN, seconds(time)),
        State::Failed(time) => ('✗', RED, seconds(time)),
    };
    let line = format!("  {symbol} {:<name_width$}  {detail}", row.name);
    let line: String = line.chars().take(view.width).collect();
    if view.color && !color.is_empty() {
        format!("{color}{line}{RESET}")
    } else {
        line
    }
}

fn seconds(time: Duration) -> String {
    format!("{:.1}s", time.as_secs_f64())
}

fn counts(view: &View<'_>) -> String {
    let count =
        |wanted: fn(&State) -> bool| view.rows.iter().filter(|row| wanted(&row.state)).count();
    let passed = count(|state| matches!(state, State::Passed(_)));
    let failed =
        count(|state| matches!(state, State::Failed(_))) + usize::from(view.repoctl_failed);
    let line = if let Some(time) = view.finished_in {
        format!(
            "  {passed} passed, {failed} failed in {:.1}s",
            time.as_secs_f64()
        )
    } else {
        let mut parts = vec![format!("{passed} passed"), format!("{failed} failed")];
        for (number, word) in [
            (count(|state| matches!(state, State::Running(_))), "running"),
            (count(|state| matches!(state, State::Waiting)), "waiting"),
        ] {
            if number > 0 {
                parts.push(format!("{number} {word}"));
            }
        }
        format!("  {}", parts.join(", "))
    };
    line.chars().take(view.width).collect()
}
