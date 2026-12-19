//! The `[[allowlists]]` tables of the generated gitleaks config.

use toml::Value;

use crate::exceptions::Rule;

#[cfg(test)]
mod tests;

const COMMENT: &str = "\n# From the gitleaks `allowlists` rules of repoctl.toml. A finding is allowed only when \
                       its file,\n# its exact secret, and its rule (when given) match one table.\n";

/// The characters that Go regular expressions read as syntax, as in Go `regexp.QuoteMeta`.
const SYNTAX: &str = r"\.+*?()|[]{}^$";

/// Adds one `[[allowlists]]` table for each entry of the `allowlists` rules to `content`.
/// `validate` has checked each entry. `condition = "AND"` makes a finding match the path and
/// the secret; with the default `OR`, the path alone would allow all secrets of the file.
pub(super) fn render(content: &str, rules: &[&Rule]) -> String {
    let mut text = content.to_owned();
    text.push_str(COMMENT);
    let entries = rules
        .iter()
        .filter_map(|rule| rule.value.as_array())
        .flatten();
    for entry in entries {
        let reason = entry.get("reason").cloned().unwrap_or(Value::from(""));
        text.extend([
            "\n[[allowlists]]\ndescription = ",
            &reason.to_string(),
            "\n",
        ]);
        text.push_str("condition = \"AND\"\nregexTarget = \"secret\"\n");
        for (key, name, exact) in [
            ("paths", "paths", true),
            ("secrets", "regexes", true),
            ("rules", "targetRules", false),
        ] {
            let Some(items) = entry.get(key).and_then(Value::as_array) else {
                continue;
            };
            let values = items
                .iter()
                .filter_map(Value::as_str)
                .map(|item| {
                    Value::from(if exact {
                        pattern(item)
                    } else {
                        item.to_owned()
                    })
                })
                .collect();
            text.extend([name, " = ", &Value::Array(values).to_string(), "\n"]);
        }
    }
    text
}

/// An anchored Go regular expression that matches `text` and nothing else.
fn pattern(text: &str) -> String {
    let mut pattern = String::from("^");
    for character in text.chars() {
        if SYNTAX.contains(character) {
            pattern.push('\\');
        }
        pattern.push(character);
    }
    pattern.push('$');
    pattern
}
