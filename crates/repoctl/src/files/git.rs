use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;

use crate::error::{Fatal, Result};

/// Runs `git` with `args` in `directory`, sends `input` to its stdin, and returns its stdout.
pub(crate) fn run(directory: &Path, args: &[&str], input: &[u8]) -> Result<Vec<u8>> {
    let failed = |error: std::io::Error| Fatal::one(format!("cannot run git: {error}"));
    let mut child = Command::new("git")
        .args(args)
        .current_dir(directory)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(failed)?;
    let stdin = child.stdin.take();
    // Git writes its output while it reads the input, so the two must not block each other.
    let output = thread::scope(|scope| {
        scope.spawn(move || stdin.map(|mut pipe| pipe.write_all(input)));
        child.wait_with_output()
    })
    .map_err(failed)?;
    if output.status.success() {
        return Ok(output.stdout);
    }
    let reason = String::from_utf8_lossy(&output.stderr);
    Err(Fatal::one(format!(
        "`git {}` failed: {}",
        args.join(" "),
        reason.trim()
    )))
}
