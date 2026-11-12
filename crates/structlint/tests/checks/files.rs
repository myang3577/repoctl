use std::path::Path;

use structlint::{Error, Rule};

use super::{TestResult, repeat_lines, rules};

#[test]
fn five_hundred_lines_pass() -> TestResult {
    assert_eq!(rules("a.py", &repeat_lines("x = 1", 500))?, []);
    Ok(())
}

#[test]
fn five_hundred_and_one_lines_fail() -> TestResult {
    assert_eq!(
        rules("a.py", &repeat_lines("x = 1", 501))?,
        [(Rule::FileLength, Some(501))]
    );
    Ok(())
}

#[test]
fn syntax_errors_are_reported_and_stop_other_checks() -> TestResult {
    let text = format!("fn f( {{\n{}", repeat_lines("// why", 4));
    let result = rules("a.rs", &text)?;
    assert_eq!(result.len(), 1);
    assert_eq!(
        result.first().map(|(rule, _)| *rule),
        Some(Rule::ParseError)
    );
    Ok(())
}

#[test]
fn unsupported_extensions_are_an_error() {
    let result = structlint::check_source(Path::new("a.go"), "package a\n");
    assert!(matches!(result, Err(Error::UnsupportedLanguage(_))));
    let measured = structlint::measure_functions(Path::new("a.go"), "package a\n");
    assert!(matches!(measured, Err(Error::UnsupportedLanguage(_))));
}

#[test]
fn errors_describe_the_path() {
    let error = Error::UnsupportedLanguage(Path::new("a.go").to_path_buf());
    assert_eq!(error.to_string(), "unsupported language: a.go");
    assert!(std::error::Error::source(&error).is_none());
}

#[test]
fn each_rule_has_a_name_and_a_fix() {
    let rules = [
        Rule::FileLength,
        Rule::DirectorySize,
        Rule::CommentBlock,
        Rule::DocCommentBlock,
        Rule::CommentWidth,
        Rule::FunctionLength,
        Rule::CognitiveComplexity,
        Rule::ParseError,
    ];
    for rule in rules {
        assert_eq!(rule.to_string(), rule.name());
        assert!(rule.help().ends_with('.'));
    }
}
