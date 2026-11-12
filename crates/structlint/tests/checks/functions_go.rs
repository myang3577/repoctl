use structlint::Rule;

use super::{TestResult, repeat_lines, rules};

fn go_function(code_lines: usize) -> String {
    // The signature and closing brace are code lines too.
    format!(
        "package a\n\nfunc f() {{\n{}}}\n",
        repeat_lines("\tg()", code_lines - 2)
    )
}

#[test]
fn hundred_code_lines_pass_and_more_fail() -> TestResult {
    assert_eq!(rules("a.go", &go_function(100))?, []);
    assert_eq!(
        rules("a.go", &go_function(101))?,
        [(Rule::FunctionLength, Some(3))]
    );
    Ok(())
}

#[test]
fn methods_are_measured_and_closures_belong_to_the_function() -> TestResult {
    let body = repeat_lines("\t\tg()", 99);
    let method =
        format!("package a\n\nfunc (t T) m() {{\n\tf := func() {{\n{body}\t}}\n\tf()\n}}\n");
    let functions = structlint::measure_functions(std::path::Path::new("a.go"), &method)?;
    let found: Vec<(&str, usize)> = functions
        .iter()
        .map(|function| (function.name.as_str(), function.code_lines))
        .collect();
    assert_eq!(found, [("m", 104)]);
    assert_eq!(rules("a.go", &method)?, [(Rule::FunctionLength, Some(3))]);
    Ok(())
}

#[test]
fn complexity_over_the_limit_fails() -> TestResult {
    let body = repeat_lines("\tif a {\n\t}", 16);
    let text = format!("package a\n\nfunc f(a bool) {{\n{body}}}\n");
    assert_eq!(
        rules("a.go", &text)?,
        [(Rule::CognitiveComplexity, Some(3))]
    );
    Ok(())
}

#[test]
fn a_file_that_does_not_parse_fails() -> TestResult {
    assert_eq!(
        rules("a.go", "package a\n\nfunc (\n")?,
        [(Rule::ParseError, Some(3))]
    );
    Ok(())
}
