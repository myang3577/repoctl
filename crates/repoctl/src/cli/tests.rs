use super::{Command, parse};

fn parsed(args: &[&str]) -> Option<Command> {
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    parse(&args).ok()
}

#[test]
fn commands() {
    assert_eq!(parsed(&["check"]), Some(Command::Check { staged: false }));
    assert_eq!(
        parsed(&["check", "--staged"]),
        Some(Command::Check { staged: true })
    );
    assert_eq!(parsed(&["hook", "install"]), Some(Command::HookInstall));
    assert_eq!(parsed(&["fix"]), Some(Command::Fix));
    assert_eq!(parsed(&["tools"]), Some(Command::Tools { all: false }));
    assert_eq!(
        parsed(&["tools", "--all"]),
        Some(Command::Tools { all: true })
    );
    assert_eq!(parsed(&["--help"]), Some(Command::Help));
    assert_eq!(parsed(&["-h"]), Some(Command::Help));
    assert_eq!(parsed(&["--version"]), Some(Command::Version));
    assert_eq!(parsed(&["-V"]), Some(Command::Version));
}

#[test]
fn anything_else_is_an_error_with_the_usage() {
    for args in [
        &[][..],
        &["check", "--all"],
        &["hook"],
        &["hook", "remove"],
        &["lint"],
        &["--all"],
        &["tools", "x"],
    ] {
        let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
        let message = parse(&args).err().map(|fatal| fatal.to_string());
        assert!(
            message.is_some_and(|text| text.contains("Usage: repoctl")),
            "{args:?}"
        );
    }
}

#[test]
fn fix_staged_is_a_usage_error() {
    let args = ["fix".to_owned(), "--staged".to_owned()];
    let message = parse(&args).err().map(|fatal| fatal.to_string());
    assert_eq!(
        message.as_deref(),
        Some("`--staged` is valid for `check` only")
    );
}
