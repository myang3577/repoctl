//! The Go tools through the real tools, on a copy of the module in `tests/fixtures`. The
//! tests need mise, the Go toolchain, and the network.

use std::error::Error;
use std::fs;
use std::path::Path;

use tempfile::TempDir;

use super::common::{TestResult, check, fixed, git, repoctl, text, write};

const MISE: &str = "[tools]\ngo = \"1.27.4\"\n";

/// A bad file for each Go tool: it is not formatted, it has an unused function, it has a
/// forbidden import, and it has a wrong `Printf` verb.
const BAD: &str = "package greeting\n\nimport (\n\t\"fmt\"\n\t\"io/ioutil\"\n)\n\nfunc  bad( ) {\n\tfmt.Printf(\"%d\", \"x\")\n\t_ = ioutil.Discard\n}\n";

fn copy(from: &Path, to: &Path) -> TestResult {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// A Git repository with a copy of the fixture module `name` and the pin of Go, where
/// `repoctl fix` has written the generated files.
fn module(name: &str) -> Result<TempDir, Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    git(dir.path(), &["init", "-q"])?;
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    copy(&fixture, dir.path())?;
    write(dir.path(), &[("mise.toml", MISE)])?;
    fixed(dir.path())?;
    Ok(dir)
}

#[test]
fn the_passing_module_exits_zero() -> TestResult {
    let dir = module("go-module")?;
    let output = repoctl(dir.path(), &["check"])?;
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stdout));
    Ok(())
}

#[test]
fn a_failing_module_exits_one_and_each_tool_reports() -> TestResult {
    let dir = module("go-module")?;
    write(dir.path(), &[("bad.go", BAD)])?;
    let mut mod_file = fs::read_to_string(dir.path().join("go.mod"))?;
    mod_file.push_str("\nrequire golang.org/x/text v0.44.0\n");
    write(dir.path(), &[("go.mod", &mod_file)])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1), "{out}");
    for tool in [
        "gofmt",
        "golangci-lint",
        "deadcode",
        "go-vet",
        "go-mod-tidy",
    ] {
        assert!(out.contains(&format!("{tool}: failed\n")), "{tool}\n{out}");
    }
    assert!(out.contains("(depguard)"), "{out}");
    assert!(out.contains("unreachable func: bad"), "{out}");
    Ok(())
}

#[test]
fn fix_formats_the_file_and_tidies_the_module() -> TestResult {
    let dir = module("go-module")?;
    write(
        dir.path(),
        &[
            (
                "shout/shout.go",
                "// Package shout changes the case of text.\npackage shout\n\nimport \"strings\"\n\n// Upper returns text in upper case.\nfunc Upper(text string) string { return strings.ToUpper( text ) }\n",
            ),
            (
                "go.mod",
                "module example.com/fixture\n\ngo 1.27\n\nrequire golang.org/x/text v0.44.0\n",
            ),
        ],
    )?;
    let output = repoctl(dir.path(), &["fix"])?;
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stdout));
    let shout = fs::read_to_string(dir.path().join("shout/shout.go"))?;
    assert!(shout.contains("strings.ToUpper(text)"), "{shout}");
    let mod_file = fs::read_to_string(dir.path().join("go.mod"))?;
    assert!(!mod_file.contains("x/text"), "{mod_file}");
    Ok(())
}

#[test]
fn a_library_without_tests_or_a_main_package_skips_deadcode() -> TestResult {
    let dir = module("go-module")?;
    fs::remove_file(dir.path().join("greeting_test.go"))?;
    fs::remove_file(dir.path().join("shout/shout_test.go"))?;
    let output = repoctl(dir.path(), &["check"])?;
    let out = text(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{out}");
    assert!(!out.contains("deadcode"), "{out}");
    let listed = text(&repoctl(dir.path(), &["tools"])?.stdout);
    assert!(listed.contains("golangci-lint: "), "{listed}");
    assert!(!listed.contains("deadcode: "), "{listed}");
    Ok(())
}

#[test]
fn a_main_package_passes_deadcode_without_test_roots() -> TestResult {
    let dir = module("go-main")?;
    let output = repoctl(dir.path(), &["check"])?;
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stdout));
    let listed = text(&repoctl(dir.path(), &["tools"])?.stdout);
    assert!(listed.contains("deadcode: "), "{listed}");
    Ok(())
}

#[test]
fn a_main_package_does_not_count_a_function_that_only_a_test_calls() -> TestResult {
    let dir = module("go-main")?;
    let mut main_file = fs::read_to_string(dir.path().join("main.go"))?;
    main_file.push_str(
        "\n// helper is called by a test only.\nfunc helper() string {\n\treturn \"help\"\n}\n",
    );
    let test_file = "package main\n\nimport \"testing\"\n\nfunc TestHelper(t *testing.T) {\n\tt.Parallel()\n\n\tif helper() == \"\" {\n\t\tt.Error(\"empty\")\n\t}\n}\n";
    write(
        dir.path(),
        &[("main.go", &main_file), ("helper_test.go", test_file)],
    )?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("unreachable func: helper"), "{out}");
    Ok(())
}
