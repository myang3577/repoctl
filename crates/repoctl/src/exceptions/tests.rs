use std::fs;
use std::path::PathBuf;

use super::{Allow, Exceptions, FILE, Rule, Skip, load, validate};
use crate::tools::fixtures::{BASE, MANAGED_SOURCE, config};
use crate::tools::{Markers, Scope, Tool};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const TOOL: Tool = Tool {
    source: MANAGED_SOURCE,
    config: Some(config("")),
    rule_keys: &["a.b"],
    ..BASE
};

fn loaded(text: &str) -> Result<Exceptions, String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    fs::write(dir.path().join(FILE), text).map_err(|e| e.to_string())?;
    load(dir.path()).map_err(|e| e.to_string())
}

fn files(names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(PathBuf::from).collect()
}

fn problem(result: Result<Exceptions, String>) -> String {
    result.err().unwrap_or_default()
}

#[test]
fn no_file_means_no_exceptions() -> TestResult {
    let dir = tempfile::tempdir()?;
    assert_eq!(
        load(dir.path()).map_err(|e| e.to_string())?,
        Exceptions::default()
    );
    Ok(())
}

#[test]
fn an_unreadable_file_is_an_error() -> TestResult {
    let dir = tempfile::tempdir()?;
    fs::create_dir(dir.path().join(FILE))?;
    assert!(load(dir.path()).is_err());
    Ok(())
}

#[test]
fn a_valid_file_is_read() -> TestResult {
    let parsed = loaded(
        "[[skip]]\ntool = \"demo\"\npath = \"data/\"\nreason = \"raw\"\n\n\
         [[rules]]\ntool = \"demo\"\nkey = \"a.b\"\nvalue = { x = [1] }\nreason = \"r\"\n",
    )?;
    assert_eq!(parsed.skips.len(), 1);
    assert_eq!(parsed.skips[0].path, "data/");
    assert_eq!(parsed.rules.len(), 1);
    assert_eq!(parsed.rules[0].key, "a.b");
    assert_eq!(parsed.rules_of(&["demo"]).count(), 1);
    assert_eq!(parsed.rules_of(&["other"]).count(), 0);
    Ok(())
}

#[test]
fn invalid_toml_names_the_file_and_the_line() {
    let text = problem(loaded("[[skip]\n"));
    assert!(text.contains("repoctl.toml is not valid TOML"), "{text}");
    assert!(text.contains("line 1"), "{text}");
}

#[test]
fn unknown_keys_are_errors_with_their_names() {
    let text = problem(loaded(
        "other = []\n[[skip]]\ntool = \"demo\"\npath = \"a\"\nreason = \"r\"\nextra = 1\n",
    ));
    assert!(text.contains("unknown key `other`"), "{text}");
    assert!(
        text.contains("[[skip]] entry 1: unknown key `extra`"),
        "{text}"
    );
}

#[test]
fn missing_keys_wrong_types_and_blank_reasons_are_errors() {
    let text = problem(loaded(
        "[[skip]]\ntool = 1\nreason = \"  \"\n\n[[rules]]\ntool = \"demo\"\nreason = \"r\"\n",
    ));
    assert!(text.contains("`tool` must be a string"), "{text}");
    assert!(text.contains("missing key `path`"), "{text}");
    assert!(text.contains("`reason` must not be empty"), "{text}");
    assert!(
        text.contains("[[rules]] entry 1: missing key `key`"),
        "{text}"
    );
    assert!(text.contains("missing key `value`"), "{text}");
}

#[test]
fn a_missing_reason_and_an_empty_path_are_errors() {
    let text = problem(loaded("[[skip]]\ntool = \"demo\"\npath = \"\"\n"));
    assert!(text.contains("missing key `reason`"), "{text}");
    assert!(text.contains("`path` must not be empty"), "{text}");
}

#[test]
fn an_entry_kind_must_be_an_array_of_tables() {
    let text = problem(loaded("skip = 1\nrules = [1]\n"));
    assert!(text.contains("`skip` must be an array of tables"), "{text}");
    assert!(
        text.contains("[[rules]] entry 1: must be a table"),
        "{text}"
    );
}

fn skip(tool: &str, path: &str) -> Exceptions {
    Exceptions {
        skips: vec![Skip {
            tool: tool.to_owned(),
            path: path.to_owned(),
        }],
        ..Exceptions::default()
    }
}

fn rule(tool: &str, key: &str) -> Exceptions {
    Exceptions {
        rules: vec![Rule {
            tool: tool.to_owned(),
            key: key.to_owned(),
            value: toml::Value::Boolean(true),
            files: None,
        }],
        ..Exceptions::default()
    }
}

fn invalid(exceptions: &Exceptions, names: &[&str]) -> String {
    validate(exceptions, &[TOOL], &files(names))
        .err()
        .map(|fatal| fatal.to_string())
        .unwrap_or_default()
}

#[test]
fn a_skip_of_a_file_or_a_directory_that_exists_is_valid() {
    let names = ["data/a.py", "b.py"];
    assert_eq!(invalid(&skip("demo", "data/"), &names), "");
    assert_eq!(invalid(&skip("demo", "b.py"), &names), "");
}

#[test]
fn a_skip_with_an_unknown_tool_is_an_error() {
    let text = invalid(&skip("nope", "b.py"), &["b.py"]);
    assert!(text.contains("unknown tool `nope`"), "{text}");
}

#[test]
fn a_stale_skip_is_an_error() {
    let text = invalid(&skip("demo", "gone/"), &["b.py"]);
    assert!(text.contains("no file matches"), "{text}");
    assert!(!text.contains("trailing"), "{text}");
}

#[test]
fn a_skip_of_a_directory_without_a_slash_gets_a_hint() {
    let text = invalid(&skip("demo", "data"), &["data/a.py"]);
    assert!(text.contains("A directory needs a trailing `/`"), "{text}");
}

#[test]
fn a_rule_needs_a_known_tool_and_an_allowed_key() {
    assert_eq!(invalid(&rule("demo", "a.b"), &[]), "");
    let text = invalid(&rule("nope", "a.b"), &[]);
    assert!(text.contains("unknown tool `nope`"), "{text}");
    let text = invalid(&rule("demo", "x.y"), &[]);
    assert!(
        text.contains("not allowed for demo. Allowed keys: a.b"),
        "{text}"
    );
}

#[test]
fn a_tool_without_allowed_keys_says_none() {
    let tool = Tool {
        rule_keys: &[],
        extension: None,
        project_check: None,
        setup: &[],
        optional_paths: &[],
        layouts: &[],
        ..TOOL
    };
    let text = validate(&rule("demo", "a.b"), &[tool], &[])
        .err()
        .map(|fatal| fatal.to_string())
        .unwrap_or_default();
    assert!(text.contains("Allowed keys: none"), "{text}");
}

#[test]
fn words_and_licenses_are_read() -> TestResult {
    let parsed = loaded(
        "[[words]]\nword = \"example\"\nreason = \"Game name\"\n\n\
         [[licenses]]\nlicense = \"Unicode-3.0\"\nreason = \"unicode-ident\"\n",
    )?;
    assert_eq!(parsed.words, ["example"]);
    assert_eq!(parsed.licenses, ["Unicode-3.0"]);
    Ok(())
}

#[test]
fn a_word_or_a_license_needs_its_key_and_a_reason() {
    let text = problem(loaded(
        "[[words]]\nreason = \"r\"\n[[licenses]]\nlicense = \"MIT\"\n",
    ));
    assert!(
        text.contains("[[words]] entry 1: missing key `word`"),
        "{text}"
    );
    assert!(
        text.contains("[[licenses]] entry 1: missing key `reason`"),
        "{text}"
    );
    let text = problem(loaded(
        "[[words]]\nword = \"a\"\nreason = \"r\"\nextra = 1\n",
    ));
    assert!(text.contains("unknown key `extra`"), "{text}");
}

#[test]
fn the_same_word_or_license_two_times_is_an_error() {
    let exceptions = Exceptions {
        words: vec!["a".to_owned(), "a".to_owned()],
        licenses: vec!["X".to_owned(), "X".to_owned()],
        ..Exceptions::default()
    };
    let text = invalid(&exceptions, &[]);
    assert!(
        text.contains("[[words]] a: the entry is there two times"),
        "{text}"
    );
    assert!(
        text.contains("[[licenses]] X: the entry is there two times"),
        "{text}"
    );
}

#[test]
fn a_skip_for_a_directory_tool_is_an_error() {
    let tool = Tool {
        scope: Scope::Directory {
            markers: Markers::CargoRoot,
        },
        ..TOOL
    };
    let text = validate(&skip("demo", "b.py"), &[tool], &files(&["b.py"]))
        .err()
        .map(|fatal| fatal.to_string())
        .unwrap_or_default();
    assert!(
        text.contains("runs in directories and has no file list"),
        "{text}"
    );
}

const SCOPED: &str = "[[rules]]\ntool = \"demo\"\nkey = \"a.b\"\nvalue = true\nreason = \"r\"\n";

#[test]
fn a_rule_with_files_is_read() -> TestResult {
    let parsed = loaded(&format!("{SCOPED}files = [\"src/ui/**\", \"lib/*.ts\"]\n"))?;
    assert_eq!(
        parsed.rules[0].files,
        Some(vec!["src/ui/**".to_owned(), "lib/*.ts".to_owned()])
    );
    assert_eq!(loaded(SCOPED)?.rules[0].files, None);
    Ok(())
}

#[test]
fn a_rule_with_wrong_files_is_an_error() {
    for (value, message) in [
        ("[]", "`files` must not be empty"),
        ("[\"\"]", "`files` must not have an empty glob"),
        ("[1]", "`files` must be an array of strings"),
        ("\"a\"", "`files` must be an array of strings"),
    ] {
        let text = problem(loaded(&format!("{SCOPED}files = {value}\n")));
        assert!(text.contains(message), "{value}: {text}");
    }
}

fn scoped(tool: &str, globs: &[&str]) -> Exceptions {
    let mut exceptions = rule(tool, "a.b");
    exceptions.rules[0].files = Some(globs.iter().map(|glob| (*glob).to_owned()).collect());
    exceptions
}

#[test]
fn files_that_match_a_file_are_valid() {
    let json = Tool {
        config: Some(crate::tools::Config {
            path: "demo.json",
            ..config("")
        }),
        ..TOOL
    };
    let names = files(&["src/ui/a.ts", "b.ts"]);
    let check = |globs: &[&str]| {
        validate(&scoped("demo", globs), std::slice::from_ref(&json), &names)
            .err()
            .map(|fatal| fatal.to_string())
            .unwrap_or_default()
    };
    assert_eq!(check(&["src/ui/**", "*.ts"]), "");
    let text = check(&["src/none/**", "src/ui/**"]);
    assert!(
        text.contains("the glob `src/none/**` matches no file"),
        "{text}"
    );
    assert!(!text.contains("src/ui"), "{text}");
    assert!(check(&["a{"]).contains("invalid glob"));
}

#[test]
fn files_for_a_tool_without_a_json_config_is_an_error() {
    let text = invalid(&scoped("demo", &["a.ts"]), &["a.ts"]);
    assert!(
        text.contains("`files` works only for a tool with a JSON config"),
        "{text}"
    );
}

const ALLOW: &str = "[[allow]]\ntool = \"oxlint\"\nrule = \"eslint/no-console\"\npath = \"src/log.ts\"\n\
                     reason = \"The log sink\"\n";

fn allow(tool: &str, rule: &str, path: &str) -> Allow {
    Allow {
        tool: tool.to_owned(),
        rule: rule.to_owned(),
        path: path.to_owned(),
        package: None,
    }
}

fn allowed(entries: Vec<Allow>, names: &[&str]) -> String {
    let exceptions = Exceptions {
        allows: entries,
        ..Exceptions::default()
    };
    validate(&exceptions, crate::tools::TOOLS, &files(names))
        .err()
        .map(|fatal| fatal.to_string())
        .unwrap_or_default()
}

#[test]
fn an_allow_is_read() -> TestResult {
    let parsed = loaded(ALLOW)?;
    assert_eq!(
        parsed.allows,
        [allow("oxlint", "eslint/no-console", "src/log.ts")]
    );
    assert_eq!(parsed.allows_of(&["oxlint"]).count(), 1);
    assert_eq!(parsed.allows_of(&["other"]).count(), 0);
    Ok(())
}

#[test]
fn an_allow_needs_each_key_and_a_reason() {
    let text = problem(loaded("[[allow]]\ntool = \"oxlint\"\n"));
    assert!(
        text.contains("[[allow]] entry 1: missing key `rule`"),
        "{text}"
    );
    assert!(text.contains("missing key `path`"), "{text}");
    assert!(text.contains("missing key `reason`"), "{text}");
    let text = problem(loaded(&ALLOW.replace("The log sink", "  ")));
    assert!(text.contains("`reason` must not be empty"), "{text}");
    let text = problem(loaded(&format!("{ALLOW}extra = 1\n")));
    assert!(
        text.contains("[[allow]] entry 1: unknown key `extra`"),
        "{text}"
    );
}

#[test]
fn a_valid_allow_has_no_problem() {
    let entry = allow("oxlint", "eslint/no-console", "src/log.ts");
    assert_eq!(allowed(vec![entry], &["src/log.ts"]), "");
    let entry = allow("oxlint", "eslint/no-console", "src/");
    assert_eq!(allowed(vec![entry], &["src/log.ts"]), "");
    let entry = allow("oxlint", "eslint/no-var", "src/log.ts");
    assert_eq!(allowed(vec![entry], &["src/log.ts"]), "");
}

#[test]
fn an_allow_for_an_unknown_tool_or_a_tool_without_support_is_an_error() {
    let text = allowed(vec![allow("nope", "a", "src/log.ts")], &["src/log.ts"]);
    assert!(text.contains("unknown tool `nope`"), "{text}");
    let text = allowed(vec![allow("ruff", "E501", "src/log.ts")], &["src/log.ts"]);
    assert!(
        text.contains("ruff does not support `allow`. Tools that support it: oxlint"),
        "{text}"
    );
}

#[test]
fn a_stale_allow_is_an_error_and_a_directory_gets_a_hint() {
    let entry = || allow("oxlint", "eslint/no-console", "gone/");
    let text = allowed(vec![entry()], &["src/log.ts"]);
    assert!(text.contains("no file matches"), "{text}");
    assert!(!text.contains("trailing"), "{text}");
    let text = allowed(
        vec![allow("oxlint", "eslint/no-console", "src")],
        &["src/log.ts"],
    );
    assert!(text.contains("A directory needs a trailing `/`"), "{text}");
}

#[test]
fn an_allow_for_a_rule_that_is_not_on_is_an_error() {
    let names = ["src/log.ts"];
    let text = allowed(
        vec![allow("oxlint", "import/no-named-export", "src/log.ts")],
        &names,
    );
    assert!(
        text.contains("the rule is off in the generated config"),
        "{text}"
    );
    let text = allowed(
        vec![allow("oxlint", "nextjs/no-img-element", "src/log.ts")],
        &names,
    );
    assert!(text.contains("does not turn on"), "{text}");
}

#[test]
fn the_same_allow_two_times_is_an_error() {
    let entry = || allow("oxlint", "eslint/no-console", "src/log.ts");
    let text = allowed(vec![entry(), entry()], &["src/log.ts"]);
    assert!(text.contains("the entry is there two times"), "{text}");
    let other = allow("oxlint", "eslint/no-console", "src/");
    assert_eq!(allowed(vec![entry(), other], &["src/log.ts"]), "");
}

#[test]
fn duplicate_skip_and_knip_rule_files_are_errors() {
    let skip = Skip {
        tool: "ruff".to_owned(),
        path: "a.py".to_owned(),
    };
    let exceptions = Exceptions {
        skips: vec![
            Skip {
                tool: skip.tool.clone(),
                path: skip.path.clone(),
            },
            skip,
        ],
        ..Exceptions::default()
    };
    let text = validate(&exceptions, crate::tools::TOOLS, &[PathBuf::from("a.py")])
        .err()
        .map(|fatal| fatal.to_string())
        .unwrap_or_default();
    assert!(text.contains("the entry is there two times"), "{text}");

    let knip_with_files = Exceptions {
        rules: vec![Rule {
            tool: "knip".to_owned(),
            key: "ignoreBinaries".to_owned(),
            value: toml::Value::Array(vec![toml::Value::String("task".to_owned())]),
            files: Some(vec!["src/**".to_owned()]),
        }],
        ..Exceptions::default()
    };
    let text = validate(
        &knip_with_files,
        crate::tools::TOOLS,
        &[PathBuf::from("src/a.ts")],
    )
    .err()
    .map(|fatal| fatal.to_string())
    .unwrap_or_default();
    assert!(text.contains("`files` works only"), "{text}");
}

#[test]
fn bans_skip_needs_tables_with_a_crate_and_a_reason() {
    let check = |value: toml::Value| {
        let exceptions = Exceptions {
            rules: vec![Rule {
                tool: "cargo-deny".to_owned(),
                key: "bans.skip".to_owned(),
                value,
                files: None,
            }],
            ..Exceptions::default()
        };
        validate(&exceptions, crate::tools::TOOLS, &[])
            .err()
            .map(|fatal| fatal.to_string())
    };
    let skip = |text: &str| {
        let table: toml::Table = text.parse().unwrap_or_default();
        table["skip"].clone()
    };
    let good = skip("skip = [{ crate = \"syn@2.0.119\", reason = \"Needed by Tauri.\" }]");
    assert_eq!(check(good), None);
    for bad in [
        "skip = \"syn\"",
        "skip = [\"syn\"]",
        "skip = [{ crate = \"syn\" }]",
        "skip = [{ reason = \"x\" }]",
        "skip = [{ crate = \" \", reason = \"x\" }]",
    ] {
        let text = check(skip(bad)).unwrap_or_default();
        assert!(text.contains("array of tables"), "{bad}: {text}");
    }
}
