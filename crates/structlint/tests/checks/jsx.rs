use structlint::Rule;

use super::{TestResult, rules};

#[test]
fn bare_ampersand_in_an_attribute_string_is_valid() -> TestResult {
    let text = "export const a = (\n  <A\n    nextHref=\"?historyCursor=abc&historyDir=older\"\n    other='x&y z'\n  />\n);\n";
    assert_eq!(rules("a.tsx", text)?, []);
    Ok(())
}

#[test]
fn character_reference_in_an_attribute_string_is_valid() -> TestResult {
    assert_eq!(
        rules("a.tsx", "export const a = <A x=\"a &amp; b\" />;\n")?,
        []
    );
    Ok(())
}

#[test]
fn a_syntax_error_after_a_bare_ampersand_is_still_reported() -> TestResult {
    let text = "export const a = <A x=\"a&b\" />;\nconst = ;\n";
    assert_eq!(rules("a.tsx", text)?, [(Rule::ParseError, Some(2))]);
    Ok(())
}
