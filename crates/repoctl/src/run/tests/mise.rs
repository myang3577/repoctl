use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use crate::run::mise::{
    acquire_install_lock, ensure_available, install, install_args, install_waves, lock_path_from,
    prepare,
};
use crate::select::Selection;
use crate::tools::fixtures::BASE;
use crate::tools::{Setup, Source, Tool};

const BUILT_IN: Tool = Tool {
    name: "inside",
    ..BASE
};

const MISSING: Tool = Tool {
    name: "missing",
    source: Source::Managed {
        package: "repoctl-no-such-package",
        version: "1.0.0",
        runtime: &[],
    },
    ..BASE
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn selection(tool: &Tool) -> Selection<'_> {
    Selection {
        tool,
        files: vec![PathBuf::from("a.py")],
        matched: Vec::new(),
        directories: Vec::new(),
        arguments: Vec::new(),
    }
}

#[test]
fn built_in_tools_need_no_mise() {
    assert!(prepare(&[selection(&BUILT_IN)], Path::new(".")).is_ok());
}

#[test]
fn a_missing_program_gives_the_install_help() {
    let error = ensure_available("repoctl-no-such-program")
        .err()
        .map(|e| e.to_string());
    let text = error.unwrap_or_default();
    assert!(text.contains("cannot run repoctl-no-such-program"));
    assert!(text.contains("curl https://mise.run | sh"));
    assert!(text.contains("https://mise.jdx.dev/getting-started.html"));
}

#[test]
fn a_program_that_starts_is_available() {
    assert!(ensure_available("git").is_ok());
}

#[test]
fn an_install_with_a_missing_program_is_a_problem() {
    let problem = install(
        "repoctl-no-such-program",
        &std::env::temp_dir(),
        &[("a", "1")],
    );
    assert!(problem.is_some_and(|text| text.starts_with("cannot run repoctl-no-such-program")));
}

#[test]
fn a_package_that_does_not_exist_stops_the_run() {
    let error = prepare(&[selection(&BUILT_IN), selection(&MISSING)], Path::new(".")).err();
    let text = error.map(|fatal| fatal.to_string()).unwrap_or_default();
    assert!(
        text.contains("cannot install repoctl-no-such-package@1.0.0"),
        "{text}"
    );
}

const JQ: Tool = Tool {
    name: "project",
    source: Source::Project {
        toolchain: "jq",
        install_hint: "Pin jq in mise.toml.",
        version: &["jq", "--version"],
        pinned: &[],
    },
    ..BUILT_IN
};

const BROKEN_VERSION: Tool = Tool {
    source: Source::Project {
        toolchain: "jq",
        install_hint: "Pin jq in mise.toml.",
        version: &["jq", "--no-such-flag"],
        pinned: &[],
    },
    ..JQ
};

fn project_problem(tool: &Tool, pin: Option<&str>) -> Result<String, Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    if let Some(pin) = pin {
        std::fs::write(
            dir.path().join("mise.toml"),
            format!("[tools]\njq = \"{pin}\"\n"),
        )?;
    }
    let error = prepare(&[selection(tool)], dir.path()).err();
    Ok(error.map(|fatal| fatal.to_string()).unwrap_or_default())
}

#[test]
fn a_project_tool_with_a_pin_in_the_repository_passes() -> TestResult {
    assert_eq!(project_problem(&JQ, Some("1.7.1"))?, "");
    Ok(())
}

#[test]
fn a_project_tool_without_a_pin_gives_the_install_hint() -> TestResult {
    let text = project_problem(&JQ, None)?;
    assert!(text.contains("does not pin `jq`"), "{text}");
    assert!(text.contains("Pin jq in mise.toml."), "{text}");
    Ok(())
}

#[test]
fn a_project_tool_whose_version_command_fails_gives_the_install_hint() -> TestResult {
    let text = project_problem(&BROKEN_VERSION, Some("1.7.1"))?;
    assert!(text.contains("`jq --no-such-flag` failed"), "{text}");
    assert!(text.contains("Pin jq in mise.toml."), "{text}");
    Ok(())
}

const NEEDS_MODULES: Tool = Tool {
    name: "needs-modules",
    setup: &[Setup {
        path: "node_modules",
        hint: "Run the package install.",
    }],
    ..BUILT_IN
};

fn setup_problem(tools: &[&Tool], create: bool) -> Result<String, Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    if create {
        std::fs::create_dir(dir.path().join("node_modules"))?;
    }
    let selections: Vec<Selection<'_>> = tools.iter().map(|tool| selection(tool)).collect();
    let error = prepare(&selections, dir.path()).err();
    Ok(error.map(|fatal| fatal.to_string()).unwrap_or_default())
}

#[test]
fn a_missing_setup_path_gives_the_hint() -> TestResult {
    let text = setup_problem(&[&NEEDS_MODULES], false)?;
    assert!(text.contains("node_modules is missing in "), "{text}");
    assert!(
        text.contains("(needed by needs-modules). Run the package install."),
        "{text}"
    );
    Ok(())
}

#[test]
fn a_setup_path_that_exists_passes() -> TestResult {
    assert_eq!(setup_problem(&[&NEEDS_MODULES], true)?, "");
    Ok(())
}

#[test]
fn tools_that_need_the_same_setup_path_give_one_problem() -> TestResult {
    let other = Tool {
        name: "also",
        ..NEEDS_MODULES
    };
    let text = setup_problem(&[&NEEDS_MODULES, &other], false)?;
    assert_eq!(text.matches("node_modules is missing").count(), 1, "{text}");
    assert!(text.contains("(needed by needs-modules, also)"), "{text}");
    Ok(())
}

#[test]
fn a_missing_setup_path_and_a_missing_pin_are_reported_together() -> TestResult {
    let tool = Tool {
        name: "both",
        setup: NEEDS_MODULES.setup,
        ..JQ
    };
    let dir = tempfile::tempdir()?;
    let error = prepare(&[selection(&tool)], dir.path()).err();
    let text = error.map(|fatal| fatal.to_string()).unwrap_or_default();
    assert!(text.contains("node_modules is missing"), "{text}");
    assert!(text.contains("does not pin `jq`"), "{text}");
    Ok(())
}

#[test]
fn a_tool_is_installed_in_one_command_with_its_runtime_packages() {
    assert_eq!(
        install_args(&[("uv", "0.13.7"), ("pipx:vulture", "2.16")]),
        ["install", "uv@0.13.7", "pipx:vulture@2.16"]
    );
}

#[test]
fn parse_installed_extracts_only_installed_versions() {
    let json = r#"{
        "ruff": [
            {"version": "0.17.4", "installed": true},
            {"version": "0.16.0", "installed": false}
        ],
        "bad": "ignored"
    }"#;
    let found = crate::run::mise::parse_installed(json);
    assert!(found.contains(&("ruff".to_owned(), "0.17.4".to_owned())));
    assert!(!found.contains(&("ruff".to_owned(), "0.16.0".to_owned())));
    assert!(crate::run::mise::parse_installed("not json").is_empty());
}

#[test]
fn hoisted_workspace_setup_path_in_parent_passes() -> TestResult {
    let dir = tempfile::tempdir()?;
    std::fs::create_dir_all(dir.path().join("node_modules"))?;
    std::fs::create_dir_all(dir.path().join("packages/app"))?;
    let tool = Tool {
        scope: crate::tools::Scope::Directory {
            markers: crate::tools::Markers::FileName("tsconfig.json"),
        },
        ..NEEDS_MODULES
    };
    let selection = Selection::in_directories(&tool, &["packages/app"]);
    assert!(prepare(&[selection], dir.path()).is_ok());
    Ok(())
}

#[test]
fn parse_env_extracts_string_values_and_resolve_program_finds_executable() -> TestResult {
    let vars = crate::run::mise::parse_env(br#"{"PATH": "/bin", "NUM": 1}"#);
    assert_eq!(vars, vec![("PATH".to_owned(), "/bin".into())]);
    assert_eq!(crate::run::mise::parse_env(b"not json"), Vec::new());

    let dir = tempfile::tempdir()?;
    let tool = dir.path().join("demo-bin");
    std::fs::write(&tool, "#!/bin/sh\n")?;
    std::fs::set_permissions(&tool, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
    let env = vec![("PATH".to_owned(), dir.path().as_os_str().to_os_string())];
    assert_eq!(
        crate::run::resolve_program("demo-bin".as_ref(), &env),
        tool.as_os_str()
    );
    assert_eq!(
        crate::run::resolve_program("./demo-bin".as_ref(), &env),
        std::ffi::OsStr::new("./demo-bin")
    );
    assert_eq!(
        crate::run::resolve_program("missing-bin".as_ref(), &env),
        std::ffi::OsStr::new("missing-bin")
    );
    Ok(())
}

#[test]
fn install_waves_batches_wave1_and_groups_wave2_by_runtime() {
    let node = ("node", "26.13.1");
    let uv = ("uv", "0.13.7");
    let ruff = ("ruff", "0.17.4");
    let jscpd = ("npm:jscpd", "5.4.3");
    let mdlint = ("npm:markdownlint-cli2", "0.24.0");
    let vulture = ("pipx:vulture", "2.16");

    let packages = BTreeMap::from([
        (ruff, vec![]),
        (jscpd, vec![node]),
        (mdlint, vec![node]),
        (vulture, vec![uv]),
    ]);
    let runtimes = BTreeSet::from([node, uv]);

    let empty = HashSet::new();
    let waves = install_waves(&packages, &runtimes, &empty);
    assert_eq!(
        waves,
        vec![
            vec![vec![node, uv, ruff]],
            vec![vec![node, jscpd, mdlint], vec![uv, vulture]],
        ]
    );

    let runtimes_installed = HashSet::from([
        ("node".to_owned(), "26.13.1".to_owned()),
        ("uv".to_owned(), "0.13.7".to_owned()),
        ("ruff".to_owned(), "0.17.4".to_owned()),
    ]);
    assert_eq!(
        install_waves(&packages, &runtimes, &runtimes_installed),
        vec![vec![vec![node, jscpd, mdlint], vec![uv, vulture]]]
    );

    let mut all_installed = runtimes_installed;
    all_installed.insert(("npm:jscpd".to_owned(), "5.4.3".to_owned()));
    all_installed.insert(("npm:markdownlint-cli2".to_owned(), "0.24.0".to_owned()));
    all_installed.insert(("pipx:vulture".to_owned(), "2.16".to_owned()));
    assert_eq!(install_waves(&packages, &runtimes, &all_installed).len(), 0);
}

#[test]
fn lock_path_from_follows_mise_data_dir_precedence() {
    let os = OsString::from;
    assert_eq!(
        lock_path_from(Some(os("/custom")), Some(os("/xdg")), Some(os("/home"))),
        PathBuf::from("/custom/.repoctl-install.lock")
    );
    assert_eq!(
        lock_path_from(Some(os("")), Some(os("/xdg")), Some(os("/home"))),
        PathBuf::from("/xdg/mise/.repoctl-install.lock")
    );
    assert_eq!(
        lock_path_from(None, Some(os("")), Some(os("/home"))),
        PathBuf::from("/home/.local/share/mise/.repoctl-install.lock")
    );
    assert_eq!(
        lock_path_from(None, None, None),
        std::env::temp_dir().join(".repoctl-install.lock")
    );
}

#[test]
fn acquire_install_lock_serializes_concurrent_callers_and_reports_errors() -> TestResult {
    let dir = tempfile::tempdir()?;
    let lock = Arc::new(dir.path().join("nested/.repoctl-install.lock"));
    let active = Arc::new(AtomicUsize::new(0));
    let peak = Arc::new(AtomicUsize::new(0));
    let handles: Vec<_> = (0..4)
        .map(|_| {
            let lock = Arc::clone(&lock);
            let active = Arc::clone(&active);
            let peak = Arc::clone(&peak);
            std::thread::spawn(move || -> bool {
                let Ok(_guard) = acquire_install_lock(&lock) else {
                    return false;
                };
                let now = active.fetch_add(1, Ordering::SeqCst) + 1;
                peak.fetch_max(now, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(15));
                active.fetch_sub(1, Ordering::SeqCst);
                true
            })
        })
        .collect();
    for handle in handles {
        assert!(handle.join().is_ok_and(|ok| ok));
    }
    assert_eq!(peak.load(Ordering::SeqCst), 1);

    let blocker = dir.path().join("file");
    std::fs::write(&blocker, "")?;
    let parent_err = acquire_install_lock(&blocker.join("lock"))
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(
        parent_err.contains("cannot create lock directory"),
        "{parent_err}"
    );

    let open_err = acquire_install_lock(dir.path())
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(open_err.contains("cannot open lock file"), "{open_err}");
    Ok(())
}
