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
fn the_line_is_the_first_code_line_over_the_limit() -> TestResult {
    let text = format!("# note\n\n{}", repeat_lines("x = 1", 501));
    assert_eq!(rules("a.py", &text)?, [(Rule::FileLength, Some(503))]);
    Ok(())
}

#[test]
fn python_comments_and_docstrings_do_not_count() -> TestResult {
    let body = repeat_lines("x = 1\n# note\n", 500);
    let text = format!("\"\"\"Module\ndocstring.\n\"\"\"\n\n{body}");
    assert_eq!(rules("a.py", &text)?, []);
    Ok(())
}

#[test]
fn rust_comments_do_not_count() -> TestResult {
    let unit = "/// Doc.\nconst A: u8 = 1;\n// note\n/* block\nblock */\n\n";
    assert_eq!(rules("a.rs", &unit.repeat(500))?, []);
    assert_eq!(
        rules("a.rs", &unit.repeat(501))?,
        [(Rule::FileLength, Some(501 * 6 - 4))]
    );
    Ok(())
}

#[test]
fn typescript_comments_do_not_count() -> TestResult {
    let unit = "/** Doc. */\nconst a = 1;\n// note\n/* block\nblock */\n\n";
    assert_eq!(rules("a.ts", &unit.repeat(500))?, []);
    assert_eq!(
        rules("a.ts", &unit.repeat(501))?,
        [(Rule::FileLength, Some(501 * 6 - 4))]
    );
    Ok(())
}

#[test]
fn a_line_with_code_and_a_comment_counts() -> TestResult {
    let text = format!("{}x = 1\n", repeat_lines("x = 1  # note\nx = 1", 250));
    assert_eq!(rules("a.py", &text)?, [(Rule::FileLength, Some(501))]);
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
fn import_type_queries_are_valid_as_first_generic_arguments() -> TestResult {
    for path in ["a.ts", "a.tsx", "a.mts", "a.cts"] {
        assert_eq!(
            rules(
                path,
                "const value = await original<typeof import(\"module\")>();\n"
            )?,
            [],
            "{path}"
        );
    }
    Ok(())
}

#[test]
fn import_type_query_members_and_instantiations_are_valid() -> TestResult {
    let text = "const factory = vi.fn<typeof import(\"react-dom/client\").createRoot>();\ntype Props = ComponentProps<typeof import(\"recharts\").AreaChart<Point>>;\n";
    for path in ["a.ts", "a.tsx", "a.mts", "a.cts"] {
        assert_eq!(rules(path, text)?, [], "{path}");
    }
    Ok(())
}

#[test]
fn generic_arrow_mocks_keep_imported_props_and_instantiated_component_types() -> TestResult {
    let text = r#"import type React from "react";
import type { AreaProps } from "recharts";
const charts = {
  Area: <Point, Axis>({ dataKey }: AreaProps<Point, Axis>) => <div data-key={dataKey} />,
  AreaChart: <Point,>({ children }: React.ComponentProps<typeof import("recharts").AreaChart<Point>>) => <div>{children}</div>,
};
"#;
    assert_eq!(rules("a.tsx", text)?, []);
    Ok(())
}

#[test]
fn malformed_import_type_queries_still_fail_parsing() -> TestResult {
    for path in ["a.ts", "a.tsx", "a.mts", "a.cts"] {
        let found: Vec<_> = rules(
            path,
            "const value = original<typeof import(\"module\")>(;\n",
        )?
        .into_iter()
        .map(|(rule, _)| rule)
        .collect();
        assert_eq!(found, [Rule::ParseError], "{path}");
    }
    Ok(())
}

#[test]
fn functions_with_import_type_queries_still_enforce_length_limits() -> TestResult {
    let text = format!(
        "async function load() {{\n{}}}\n",
        repeat_lines("await original<typeof import(\"module\")>();", 99)
    );
    for path in ["a.ts", "a.tsx", "a.mts", "a.cts"] {
        assert_eq!(
            rules(path, &text)?,
            [(Rule::FunctionLength, Some(1))],
            "{path}"
        );
    }
    Ok(())
}

#[test]
fn unsupported_extensions_are_an_error() {
    let result = structlint::check_source(Path::new("a.rb"), "puts 1\n");
    assert!(matches!(result, Err(Error::UnsupportedLanguage(_))));
    let measured = structlint::measure_functions(Path::new("a.rb"), "puts 1\n");
    assert!(matches!(measured, Err(Error::UnsupportedLanguage(_))));
}

#[test]
fn errors_describe_the_path() {
    let error = Error::UnsupportedLanguage(Path::new("a.rb").to_path_buf());
    assert_eq!(error.to_string(), "unsupported language: a.rb");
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
