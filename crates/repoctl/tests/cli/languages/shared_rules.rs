//! Probes of the shared oxlint exceptions: each input fails without the exception.

use std::fmt::Write;

use super::typescript::assert_passes;
use crate::common::{TestResult, settled};

#[test]
fn a_tool_config_file_with_any_script_extension_may_default_export() -> TestResult {
    let config = "const config = { plugins: {} };\n\nexport default config;\n";
    let dir = settled(&[
        ("postcss.config.mjs", config),
        ("tailwind.config.cts", config),
    ])?;
    assert_passes(&dir)
}

#[test]
fn a_byte_array_is_accepted_as_a_parameter() -> TestResult {
    let source = "function size(bytes: Uint8Array): number {\n  return bytes.length;\n}\n\nexport { size };\n";
    let dir = settled(&[("src/bytes.ts", source)])?;
    assert_passes(&dir)
}

#[test]
fn a_function_over_fifty_lines_is_left_to_structlint() -> TestResult {
    let mut entries = String::new();
    for index in 0..60 {
        writeln!(
            entries,
            "    \"entry number {index} with a text that is long enough to keep its own line\","
        )?;
    }
    let source = format!("export function lines(): string[] {{\n  return [\n{entries}  ];\n}}\n");
    let dir = settled(&[("src/lines.ts", &source)])?;
    assert_passes(&dir)
}
