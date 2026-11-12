use structlint::Rule;

use super::{TestResult, repeat_lines, rules};

#[test]
fn three_comment_lines_pass() -> TestResult {
    let text = format!("{}fn a() {{}}\n", repeat_lines("// why", 3));
    assert_eq!(rules("a.rs", &text)?, []);
    Ok(())
}

#[test]
fn four_comment_lines_fail() -> TestResult {
    let text = format!("fn a() {{}}\n{}fn b() {{}}\n", repeat_lines("// why", 4));
    assert_eq!(rules("a.rs", &text)?, [(Rule::CommentBlock, Some(2))]);
    Ok(())
}

#[test]
fn block_comment_lines_count() -> TestResult {
    let text = "/* a\n b\n c\n d */\nfn a() {}\n";
    assert_eq!(rules("a.rs", text)?, [(Rule::CommentBlock, Some(1))]);
    Ok(())
}

#[test]
fn trailing_comments_on_adjacent_lines_join_a_block() -> TestResult {
    let text = repeat_lines("let a = 1; // why", 4);
    let text = format!("fn a() {{\n{text}}}\n");
    assert_eq!(rules("a.rs", &text)?, [(Rule::CommentBlock, Some(2))]);
    Ok(())
}

#[test]
fn blank_line_splits_blocks() -> TestResult {
    let text = format!(
        "{}\n{}",
        repeat_lines("// why", 3),
        repeat_lines("// why", 3)
    );
    assert_eq!(rules("a.rs", &text)?, []);
    Ok(())
}

#[test]
fn rust_doc_comments_have_a_separate_limit() -> TestResult {
    let ten = format!("{}fn a() {{}}\n", repeat_lines("/// doc", 10));
    assert_eq!(rules("a.rs", &ten)?, []);
    let eleven = format!("{}fn a() {{}}\n", repeat_lines("/// doc", 11));
    assert_eq!(rules("a.rs", &eleven)?, [(Rule::DocCommentBlock, Some(1))]);
    Ok(())
}

#[test]
fn doc_and_normal_comments_form_separate_blocks() -> TestResult {
    let text = format!(
        "{}{}fn a() {{}}\n",
        repeat_lines("/// doc", 2),
        repeat_lines("// why", 3)
    );
    assert_eq!(rules("a.rs", &text)?, []);
    Ok(())
}

#[test]
fn four_slashes_are_a_normal_comment() -> TestResult {
    let text = format!("{}fn a() {{}}\n", repeat_lines("//// note", 4));
    assert_eq!(rules("a.rs", &text)?, [(Rule::CommentBlock, Some(1))]);
    Ok(())
}

#[test]
fn python_comments_and_docstrings() -> TestResult {
    let comments = format!("{}x = 1\n", repeat_lines("# why", 4));
    assert_eq!(rules("a.py", &comments)?, [(Rule::CommentBlock, Some(1))]);
    let body = repeat_lines("    text", 9);
    let docstring = format!("def f():\n    \"\"\"Summary.\n{body}    \"\"\"\n    return 1\n");
    assert_eq!(
        rules("a.py", &docstring)?,
        [(Rule::DocCommentBlock, Some(2))]
    );
    Ok(())
}

#[test]
fn python_string_after_first_statement_is_not_a_docstring() -> TestResult {
    let body = repeat_lines("text", 12);
    let text = format!("x = 1\n\"\"\"\n{body}\"\"\"\n");
    assert_eq!(rules("a.py", &text)?, []);
    Ok(())
}

#[test]
fn typescript_doc_comments() -> TestResult {
    let body = repeat_lines(" * doc", 10);
    let text = format!("/**\n{body} */\nexport const a = 1;\n");
    assert_eq!(rules("a.ts", &text)?, [(Rule::DocCommentBlock, Some(1))]);
    Ok(())
}

#[test]
fn comment_width_limit() -> TestResult {
    let exact = format!("// {}\nfn a() {{}}\n", "x".repeat(97));
    assert_eq!(rules("a.rs", &exact)?, []);
    let wide = format!("// {}\nfn a() {{}}\n", "x".repeat(98));
    assert_eq!(rules("a.rs", &wide)?, [(Rule::CommentWidth, Some(1))]);
    Ok(())
}

#[test]
fn comment_width_counts_characters_not_bytes() -> TestResult {
    let text = format!("// {}\nfn a() {{}}\n", "é".repeat(97));
    assert_eq!(rules("a.rs", &text)?, []);
    Ok(())
}

#[test]
fn wide_code_lines_without_comments_pass() -> TestResult {
    let text = format!("const A: &str = \"{}\";\n", "x".repeat(120));
    assert_eq!(rules("a.rs", &text)?, []);
    Ok(())
}

#[test]
fn line_that_ends_with_a_url_passes() -> TestResult {
    let url = format!("https://example.com/{}", "x".repeat(100));
    let alone = format!("// {url}\nfn a() {{}}\n");
    assert_eq!(rules("a.rs", &alone)?, []);
    let reference = format!("/// [paper]: {url}\nfn a() {{}}\n");
    assert_eq!(rules("a.rs", &reference)?, []);
    Ok(())
}

#[test]
fn url_that_starts_after_the_limit_fails() -> TestResult {
    let text = format!("// {} https://example.com\nfn a() {{}}\n", "x".repeat(97));
    assert_eq!(rules("a.rs", &text)?, [(Rule::CommentWidth, Some(1))]);
    Ok(())
}

#[test]
fn wide_line_with_a_url_in_the_middle_fails() -> TestResult {
    let text = format!("// https://example.com {}\nfn a() {{}}\n", "x".repeat(97));
    assert_eq!(rules("a.rs", &text)?, [(Rule::CommentWidth, Some(1))]);
    Ok(())
}

/// Returns a `/** */` comment of `lines` lines, indented by `indent`.
fn jsdoc(lines: usize, indent: &str) -> String {
    let body = repeat_lines(&format!("{indent} * doc"), lines - 2);
    format!("{indent}/**\n{body}{indent} */\n")
}

#[test]
fn typescript_doc_prefix_before_a_statement_is_a_normal_comment() -> TestResult {
    let call = format!("const a = 1;\n{}f(a);\n", jsdoc(4, ""));
    assert_eq!(rules("a.ts", &call)?, [(Rule::CommentBlock, Some(2))]);
    let inside = format!("function f() {{\n{}  return 1;\n}}\n", jsdoc(4, "  "));
    assert_eq!(rules("a.ts", &inside)?, [(Rule::CommentBlock, Some(2))]);
    let last = format!("const a = 1;\n{}", jsdoc(4, ""));
    assert_eq!(rules("a.ts", &last)?, [(Rule::CommentBlock, Some(2))]);
    Ok(())
}

#[test]
fn typescript_doc_comments_before_declarations_and_members() -> TestResult {
    let doc = jsdoc(10, "  ");
    let texts = [
        format!("{}function f() {{}}\n", jsdoc(10, "")),
        format!("{}import a from 'a';\nf(a);\n", jsdoc(10, "")),
        format!("class A {{\n{doc}  x = 1;\n{doc}  m() {{}}\n}}\n"),
        format!("enum E {{\n{doc}  A,\n{doc}  B = 2,\n}}\n"),
        format!("interface I {{\n{doc}  p: number;\n{doc}  m(): void;\n}}\n"),
        format!("const o = {{\n{doc}  k: 1,\n}};\n"),
    ];
    for text in texts {
        assert_eq!(rules("a.ts", &text)?, [], "{text}");
    }
    let class = format!("class A {{\n{doc}  x = 1;\n}}\n");
    assert_eq!(rules("a.js", &class)?, []);
    Ok(())
}
