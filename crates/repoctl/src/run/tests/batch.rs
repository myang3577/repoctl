use std::path::PathBuf;

use crate::run::batch::{cost, limit, split};

fn files(count: usize) -> Vec<PathBuf> {
    // Each name has 7 characters, so each costs 16.
    (0..count)
        .map(|index| PathBuf::from(format!("aa{index:02}.py")))
        .collect()
}

fn sizes(batches: &[&[PathBuf]]) -> Vec<usize> {
    batches.iter().map(|batch| batch.len()).collect()
}

#[test]
fn batches_are_full_at_the_limit() {
    let files = files(5);
    assert_eq!(sizes(&split(20, 0, &files, 52)), [2, 2, 1]);
}

#[test]
fn one_less_than_the_limit_takes_one_file_less() {
    let files = files(5);
    assert_eq!(sizes(&split(20, 0, &files, 51)), [1, 1, 1, 1, 1]);
}

#[test]
fn everything_fits_in_one_batch() {
    let files = files(5);
    assert_eq!(sizes(&split(20, 0, &files, 1000)), [5]);
}

#[test]
fn a_file_that_is_too_big_has_its_own_batch() {
    let files = files(3);
    assert_eq!(sizes(&split(100, 0, &files, 50)), [1, 1, 1]);
}

#[test]
fn no_files_make_no_batch() {
    assert_eq!(split(20, 0, &[], 52).len(), 0);
}

#[test]
fn the_order_of_the_files_is_kept() {
    let files = files(5);
    let joined: Vec<PathBuf> = split(20, 0, &files, 52).concat();
    assert_eq!(joined, files);
}

#[test]
fn the_system_accepts_a_command_line_at_the_limit() -> std::io::Result<()> {
    let name = "a-directory/with-a-file/of-usual-length.rs";
    let count = limit() / cost(name.as_ref());
    let status = std::process::Command::new("true")
        .args(std::iter::repeat_n(name, count))
        .status()?;
    assert!(status.success());
    Ok(())
}
