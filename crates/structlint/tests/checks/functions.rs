use std::path::Path;

use structlint::Rule;

use super::{TestResult, repeat_lines, rules};

fn rust_function(code_lines: usize) -> String {
    // The signature and closing brace are code lines too.
    format!(
        "fn f() {{\n{}}}\n",
        repeat_lines("    g();", code_lines - 2)
    )
}

#[test]
fn hundred_code_lines_pass() -> TestResult {
    assert_eq!(rules("a.rs", &rust_function(100))?, []);
    Ok(())
}

#[test]
fn hundred_and_one_code_lines_fail() -> TestResult {
    assert_eq!(
        rules("a.rs", &rust_function(101))?,
        [(Rule::FunctionLength, Some(1))]
    );
    Ok(())
}

#[test]
fn blank_and_comment_lines_do_not_count() -> TestResult {
    let mut body = String::new();
    for _ in 0..40 {
        body.push_str("    g();\n\n    // why\n");
    }
    let text = format!("fn f() {{\n{body}}}\n");
    let functions = structlint::measure_functions(Path::new("a.rs"), &text)?;
    let code_lines: Vec<usize> = functions.iter().map(|f| f.code_lines).collect();
    assert_eq!(code_lines, [42]);
    Ok(())
}

#[test]
fn python_docstrings_do_not_count() -> TestResult {
    let text = format!(
        "def f():\n    \"\"\"Summary.\n\n    More.\n    \"\"\"\n{}",
        repeat_lines("    g()", 3)
    );
    let functions = structlint::measure_functions(Path::new("a.py"), &text)?;
    let code_lines: Vec<usize> = functions.iter().map(|f| f.code_lines).collect();
    assert_eq!(code_lines, [4]);
    Ok(())
}

#[test]
fn names_and_lines_are_reported() -> TestResult {
    let text = "\nexport const view = () => 1;\nfunction g() {}\n";
    let functions = structlint::measure_functions(Path::new("a.ts"), text)?;
    let names: Vec<(&str, usize)> = functions
        .iter()
        .map(|f| (f.name.as_str(), f.line))
        .collect();
    assert_eq!(names, [("view", 2), ("g", 3)]);
    Ok(())
}

#[test]
fn complexity_over_the_limit_fails() -> TestResult {
    let body = repeat_lines("    if a {}", 16);
    let text = format!("fn f(a: bool) {{\n{body}}}\n");
    assert_eq!(
        rules("a.rs", &text)?,
        [(Rule::CognitiveComplexity, Some(1))]
    );
    Ok(())
}

#[test]
fn javascript_files_are_checked() -> TestResult {
    let body = repeat_lines("  g();", 101);
    let text = format!("export function f() {{\n{body}}}\n");
    for path in ["a.js", "a.mjs", "a.cjs", "a.jsx"] {
        assert_eq!(rules(path, &text)?, [(Rule::FunctionLength, Some(1))]);
    }
    Ok(())
}

#[test]
fn jsx_in_javascript_parses() -> TestResult {
    let text = "export const View = () => <div>{a && <b />}</div>;\n";
    assert_eq!(rules("a.jsx", text)?, []);
    assert_eq!(rules("a.js", text)?, []);
    Ok(())
}

/// Returns a test file with one suite that has `tests` tests of `lines` code lines.
fn suite(call: &str, tests: usize, lines: usize) -> String {
    let body = repeat_lines("    g();", lines - 2);
    let test = format!("  it('works', () => {{\n{body}  }});\n");
    format!("{call}('unit', () => {{\n{}}});\n", test.repeat(tests))
}

#[test]
fn suite_callbacks_are_not_functions() -> TestResult {
    for call in [
        "describe",
        "describe.skip",
        "test.describe",
        "describe.each([1])",
        "suite",
    ] {
        let text = suite(call, 3, 100);
        assert_eq!(rules("a.test.ts", &text)?, [], "{call}");
        let functions = structlint::measure_functions(Path::new("a.test.ts"), &text)?;
        let lines: Vec<usize> = functions.iter().map(|f| f.line).collect();
        assert_eq!(lines, [2, 102, 202], "{call}");
    }
    let nested = format!(
        "describe('all', function () {{\n{}}});\n",
        suite("describe", 2, 100)
    );
    assert_eq!(rules("a.test.js", &nested)?, []);
    Ok(())
}

#[test]
fn tests_in_a_suite_have_the_function_limits() -> TestResult {
    let text = suite("describe", 2, 101);
    assert_eq!(
        rules("a.test.ts", &text)?,
        [
            (Rule::FunctionLength, Some(2)),
            (Rule::FunctionLength, Some(103))
        ]
    );
    Ok(())
}

#[test]
fn other_callbacks_are_functions() -> TestResult {
    let text = suite("register", 2, 100);
    assert_eq!(rules("a.ts", &text)?, [(Rule::FunctionLength, Some(1))]);
    let wrapped = format!("(() => {{\n{}}})();\n", suite("describe", 2, 100));
    let functions = structlint::measure_functions(Path::new("a.ts"), &wrapped)?;
    assert_eq!(functions.len(), 1);
    Ok(())
}
