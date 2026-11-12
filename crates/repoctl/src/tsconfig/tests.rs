use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::{REQUIRED, check_with, compare};
use crate::select::Selection;
use crate::tools::TOOLS;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn required() -> Result<Value, Box<dyn std::error::Error>> {
    Ok(serde_json::from_str(REQUIRED)?)
}

/// The options of repoctl, as `tsc --showConfig` prints them, with one more option.
fn complete() -> Result<Value, Box<dyn std::error::Error>> {
    let mut config = required()?;
    config["compilerOptions"]["target"] = json!("esnext");
    Ok(config)
}

#[test]
fn equal_options_have_no_problem() -> TestResult {
    let problems = compare("tsconfig.json", &required()?, &complete()?);
    assert_eq!(problems.join("\n"), "");
    Ok(())
}

#[test]
fn a_missing_option_is_a_problem() -> TestResult {
    let mut actual = complete()?;
    actual["compilerOptions"]
        .as_object_mut()
        .and_then(|options| options.remove("noImplicitReturns"));
    let problems = compare("a/tsconfig.json", &required()?, &actual);
    assert_eq!(
        problems,
        [
            "a/tsconfig.json: `compilerOptions.noImplicitReturns` is missing, and repoctl requires true."
        ]
    );
    Ok(())
}

#[test]
fn a_different_value_is_a_problem() -> TestResult {
    let mut actual = complete()?;
    actual["compilerOptions"]["strict"] = json!(false);
    let problems = compare("tsconfig.json", &required()?, &actual);
    assert_eq!(
        problems,
        ["tsconfig.json: `compilerOptions.strict` is false, and repoctl requires true."]
    );
    Ok(())
}

fn selection(directories: &[&str]) -> Option<Selection<'static>> {
    let tool = TOOLS.iter().find(|tool| tool.name == "tsc")?;
    Some(Selection {
        tool,
        files: Vec::new(),
        matched: Vec::new(),
        directories: directories.iter().map(PathBuf::from).collect(),
    })
}

#[test]
fn each_directory_is_checked_and_a_failed_command_is_a_problem() -> TestResult {
    let selection = selection(&["a", "b"]).ok_or("no tsc entry")?;
    let good = serde_json::to_vec(&complete()?)?;
    let problems = check_with(Path::new("/root"), &selection, |directory| {
        if directory.ends_with("a") {
            Ok(good.clone())
        } else {
            Err("`tsc --showConfig` failed:\nboom".to_owned())
        }
    })
    .map_err(|error| error.to_string())?;
    assert_eq!(
        problems,
        [format!(
            "{}: `tsc --showConfig` failed:\nboom",
            PathBuf::from("b").join("tsconfig.json").display()
        )]
    );
    Ok(())
}

#[test]
fn output_that_is_not_json_is_a_problem() -> TestResult {
    let selection = selection(&["a"]).ok_or("no tsc entry")?;
    let problems = check_with(Path::new("/root"), &selection, |_| Ok(b"no".to_vec()))
        .map_err(|error| error.to_string())?;
    assert_eq!(problems.len(), 1);
    assert!(problems[0].contains("cannot read the output of `tsc --showConfig`"));
    Ok(())
}
