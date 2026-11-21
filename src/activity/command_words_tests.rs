//! What a command says it does (fix182 t4, b720): the words of a script's first real command, and not the assignments it is set up with. The row of
//! the Thread, the pill over the field, the live line and the hooks' words ask the one function, so these say it for each of them.

use super::*;
// The one test that sets the row of the Thread beside the live line and the hooks names `chat_tools`, which only the window has; the headless test
// build (the Linux job of CI, `h: test` of the push gate) does not have it, so what only that test uses stands under the same condition.
#[cfg(feature = "gui")]
use crate::chat::{Tool, ToolState};
#[cfg(feature = "gui")]
use serde_json::json;

#[cfg(feature = "gui")]
fn execute(title: &str) -> Tool {
    Tool {
        id: "1".into(),
        title: title.into(),
        kind: "execute".into(),
        state: ToolState::Done,
        details: Vec::new(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    }
}

#[test]
fn a_script_that_begins_with_assignments_is_named_by_what_it_runs() {
    assert_eq!(command_words("rounds='/Users/me/rounds'; python3 report.py"), "python3 report.py");
    assert_eq!(command_words("CI=1 cargo test"), "cargo test");
    assert_eq!(command_words("A=1 B=\"two words\" make all"), "make all");
    assert_eq!(command_words("x=1; y=2 && echo hi"), "echo hi");
    assert_eq!(command_words("rounds='/x'\nfor f in a b; do echo $f; done"), "for f in a b; do echo $f; done");
    assert_eq!(command_words("A=\nB=2 run"), "run", "an empty value is a value");
}

#[test]
fn quotes_and_substitutions_in_a_value_do_not_end_it() {
    assert_eq!(command_words("msg='a; b && c' echo hi"), "echo hi");
    assert_eq!(command_words("now=$(date +%s; echo x) run it"), "run it");
    assert_eq!(command_words("now=$(echo $(date)) run it"), "run it");
    assert_eq!(command_words("p=\"a \\\" b\" ls"), "ls");
    assert_eq!(command_words("p=`date +%s` ls"), "ls");
    assert_eq!(command_words("p=a\\ b ls"), "ls", "an escaped space does not end it");
    assert_eq!(command_words("name='\u{65e5}\u{672c}\u{8a9e} \u{fc}n\u{ef}' echo"), "echo");
}

#[test]
fn what_is_no_assignment_is_left_as_it_is() {
    for text in ["cargo test", "git commit -m 'a=b'", "--flag=1 go", "ls a=b", "FOO", "export A=1", "a.b=c run", "=x run", "1A=2 run", "\u{43a}\u{43b}\u{44e}\u{447}=1 echo"] {
        assert_eq!(command_words(text), text, "{text}");
    }
}

#[test]
fn a_command_of_only_assignments_or_one_that_goes_on_oddly_is_left_whole() {
    for text in ["A=1", "A=1; B=2", "A=1 | cat", "A=1 & run", "A='unclosed run", "x=$((((( echo", "A=1 > out", "A=1 ) run"] {
        assert_eq!(command_words(text), text, "{text}");
    }
}

#[test]
fn the_quotes_the_agent_put_round_a_command_are_left_off() {
    assert_eq!(command_words("`cargo test`"), "cargo test");
    assert_eq!(command_words("  `A=1 cargo test`  "), "cargo test");
    assert_eq!(command_words(""), "");
}

#[cfg(feature = "gui")]
#[test]
fn the_row_the_live_line_and_the_hooks_say_the_same_command() {
    let titles = [
        "rounds='/Users/me/rounds'; python3 report.py",
        "CI=1 cargo test",
        "Run `CI=1 cargo test`",
        "Terminal: git status",
        "bash: A=1 make -j4",
        "`cargo test --release`",
        "./scripts/run.sh",
        "A=1",
    ];
    for title in titles {
        let (_, row) = crate::chat_tools::words(&execute(title), ToolState::Done);
        assert_eq!(object_of("execute", title), row, "the live line and the row say one thing of `{title}`");
        let hook = crate::hooks::step("Bash", &json!({"command": title.trim_start_matches("Run ").trim_start_matches("Terminal: ").trim_start_matches("bash: ")}));
        assert_eq!(hook, Some(format!("Ran {row}")), "and so do the hooks: `{title}`");
    }
    assert_eq!(object_of("execute", "rounds='/Users/me/rounds'; python3 report.py"), "python3 report.py");
}

/// Mended to the new fact in b1665: a command that only looks (a cat, an ls, an rg) is said by the row of the Thread as what it looks at, and the
/// live line and the hooks still say the command: the row is `Listed files`, the live line `ls -la` and the hooks `Ran ls -la`.
#[cfg(feature = "gui")]
#[test]
fn a_command_that_only_looks_is_the_look_in_the_row_and_the_command_in_the_live_line_and_the_hooks() {
    let title = "bash: A=1 ls -la";
    assert_eq!(crate::chat_tools::words(&execute(title), ToolState::Done), ("Listed".to_string(), "files".to_string()));
    assert_eq!(object_of("execute", title), "ls -la");
    assert_eq!(crate::hooks::step("Bash", &json!({"command": "A=1 ls -la"})), Some("Ran ls -la".to_string()));
}
