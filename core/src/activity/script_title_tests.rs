//! The line of a script that says what it does (`script_title`, and the lines that `command_words` leaves out): a table of scripts and the line each is titled by, over the two real scripts of Cursor's
//! unified program that began with an assignment and a `cd` (`captures/grok-1206-*`), and over hand-made ones. What is held is WHICH line is taken, never how it is drawn.

use super::script_title::MOST_SCRIPT_TITLE;
use super::*;
use serde_json::{Value, json};

/// The command of the call that a recording tells at one frame (counted from 1, as a person reads the file).
fn command_at(recording: &str, frame: usize) -> String {
    let path = crate::testkit::tree::root().join("core/src/acp/tests/captures").join(format!("{recording}.jsonl"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{recording}: {} is not read: {error}", path.display()));
    let record: Value = serde_json::from_str(text.lines().nth(frame - 1).unwrap_or_else(|| panic!("{recording} has no frame {frame}"))).expect("a line of a recording");
    let wire: Value = serde_json::from_str(record["line"].as_str().expect("the line that went over the wire")).expect("the wire's line is JSON");
    let call = &wire["params"]["update"];
    assert_eq!(call["kind"], "execute", "{recording} frame {frame} tells a command");
    call["rawInput"]["command"].as_str().expect("the command that the agent was given").to_string()
}

/// The scripts of the two frames, and the line that says what each does: the one after the assignments and the `cd` that set it up.
const RECORDED: &[(&str, usize, &str)] = &[
    ("grok-1206-run-search-edit-read", 55, "if git rev-parse --is-inside-work-tree >/dev/null 2>&1; then"),
    ("grok-1206-list-write-read-plan-run", 153, "python3 \"$APP\" > \"$SCRATCH/hello-run1.out\" 2>&1"),
];

#[test]
fn the_two_recorded_scripts_are_titled_by_the_line_after_what_sets_them_up() {
    for (recording, frame, title) in RECORDED {
        let script = command_at(recording, *frame);
        // The first line is what a row said before: an assignment of the agent's own scratch folder.
        assert!(script.lines().next().is_some_and(|first| first.starts_with("SCRATCH=")), "{recording} frame {frame}: it begins with an assignment");
        assert_eq!(script_title(&script), *title, "{recording} frame {frame}");
        // The words that the row, the pill and the line say of it begin with that line too, and keep the lines after it for the card.
        assert_eq!(command_words(&script).lines().next(), Some(*title), "{recording} frame {frame}");
        assert!(command_words(&script).lines().count() > 1, "{recording} frame {frame}: the rest of the script is not lost");
    }
}

#[test]
fn a_script_is_titled_by_its_first_line_that_does_more_than_set_up_the_others() {
    for (script, title) in [
        // What only sets a script up: blank lines, a comment, `set`, `export`, `cd` and a bare assignment, in any order.
        ("cd /tmp/work\nls -la", "ls -la"),
        ("SCRATCH=/tmp/x\ncd /tmp/work\nmake", "make"),
        ("# build it\nset -euo pipefail\nexport CI=1\ncargo build --release", "cargo build --release"),
        ("\n\n  cd src\n  make\n", "make"),
        ("set +x\nA=1 B=\"two words\"\n\ncargo test", "cargo test"),
        ("export A=1 B=\"two words\" LANG\nexport -n C\ncargo test", "cargo test"),
        ("export PATH=\"$PWD/bin:$PATH\"  # first\ncd \"/tmp/my dir\" # then\ncd -\nrun.sh", "run.sh"),
        ("#!/bin/sh\ncd '/tmp/a b'\nnpm test -- --watch=false", "npm test -- --watch=false"),
        ("cd C:\\work\r\ncargo test\r\n", "cargo test"),
        // A line that did the set-up on the same line is read as it always was.
        ("cd /x && cargo test\nls", "cargo test"),
        ("CI=1 cargo test\nls", "cargo test"),
        ("rounds='/x'; python3 report.py", "python3 report.py"),
        // A script that begins with its command is titled by it.
        ("cargo test", "cargo test"),
        ("python3 - <<'EOF'\n# not a comment of the script\nprint(1)\nEOF", "python3 - <<'EOF'"),
        ("cat > notes.md <<'EOF'\ncd /nowhere\nEOF", "cat > notes.md <<'EOF'"),
        ("for f in a b; do\n  echo $f\ndone", "for f in a b; do"),
    ] {
        assert_eq!(script_title(script), title, "{script:?}");
    }
}

#[test]
fn a_line_that_does_more_than_set_up_is_the_title_though_it_begins_like_a_set_up() {
    for script in [
        // Another command after it on the line.
        "export CI=1 && cargo test\nls",
        "set -e; cargo test\nls",
        "cd /x || exit 1\nmake",
        "cd /x | tee log\nmake",
        // A folder that is put together, a line that goes on, a name with nothing to set.
        "cd $(dirname \"$0\")\nmake",
        "cd \"$(dirname \"$0\")\"\nmake",
        "export A=1 \\\n  B=2\nls",
        "set\nls",
        "export\nls",
        "cd\nls",
        // An assignment with a command after it is that command.
        "A=1 B=2 cargo test\nls",
    ] {
        let first = script.lines().next().unwrap();
        let title = script_title(script);
        // The command that is said is the first line, or what that line says after its own assignment.
        assert!(first.ends_with(title) || title == first.trim_end_matches('\\').trim(), "{script:?} is titled {title:?}");
        assert!(script.contains(title), "{script:?}: a title is a piece of the script");
    }
    assert_eq!(script_title("export CI=1 && cargo test\nls"), "export CI=1 && cargo test");
    assert_eq!(script_title("cd /x || exit 1\nmake"), "cd /x || exit 1");
    assert_eq!(script_title("cd $(dirname \"$0\")\nmake"), "cd $(dirname \"$0\")");
    assert_eq!(script_title("set\nls"), "set");
    assert_eq!(script_title("A=1 B=2 cargo test\nls"), "cargo test");
}

#[test]
fn a_script_of_nothing_but_a_set_up_is_titled_by_its_first_line() {
    for (script, title) in [
        ("A=1\nB=2", "A=1"),
        ("# only a comment", "# only a comment"),
        ("set -e\n# note\n", "set -e"),
        ("cd /x\n\n\n", "cd /x"),
        ("\n\n  export A=1  \ncd /x", "export A=1"),
        ("", ""),
        ("   \n\n", ""),
    ] {
        assert_eq!(script_title(script), title, "{script:?}");
    }
}

#[test]
fn the_title_of_a_script_is_cut_where_no_cluster_is_torn() {
    let long = format!("cd /x\n{}\nls", "z".repeat(MOST_SCRIPT_TITLE * 3));
    assert_eq!(script_title(&long).chars().count(), MOST_SCRIPT_TITLE);
    // A letter with its accent is one cluster of two chars, and a family is seven: the cut leaves none of them half.
    for unit in ["e\u{301}", "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}", "\u{1f1f7}\u{1f1fa}"] {
        let script = format!("{}\nls", unit.repeat(MOST_SCRIPT_TITLE));
        let title = script_title(&script);
        assert!(title.chars().count() <= MOST_SCRIPT_TITLE, "{unit:?}");
        assert!(title.len().is_multiple_of(unit.len()) && !title.is_empty(), "{unit:?}: a whole number of clusters");
    }
    let short = "cargo test --release";
    assert_eq!(script_title(short), short);
}

#[test]
fn a_title_is_never_more_than_a_piece_of_the_script_whatever_the_script_is() {
    let repeated = "cd /x\nls\n".repeat(50);
    for script in ["", "\n", "cd", "cd ", "cd '", "cd \"a", "export ", "export A='", "set -", "A=", "A='\ncd /x", "\u{feff}cd /x\nls", "cd /x\n\u{0}\nls", "# \u{1f600}\ncd /x\nls", "`cd /x\nls`", repeated.as_str()] {
        let title = script_title(script);
        assert!(title.is_empty() || script.contains(title), "{script:?} is titled {title:?}");
        assert!(!title.contains('\n'), "{script:?}: a title is one line");
    }
}

#[test]
fn what_the_row_the_live_line_and_the_hooks_say_of_a_script_begins_with_its_title() {
    for (recording, frame, title) in RECORDED {
        let script = command_at(recording, *frame);
        let said = format!("Execute `{script}`");
        assert_eq!(object_of("execute", &said).lines().next(), Some(*title), "the live line says it: {recording} frame {frame}");
        assert_eq!(crate::hooks::step("Bash", &json!({"command": script})), crate::hooks::shorten(&format!("Ran {title}")), "and the hooks: {recording} frame {frame}");
    }
}

#[cfg(feature = "gui")]
#[test]
fn the_row_of_a_script_says_its_title_and_keeps_the_script_for_its_card() {
    use crate::chat::{Tool, ToolState};
    for (recording, frame, title) in RECORDED {
        let script = command_at(recording, *frame);
        let tool = Tool {
            id: "T1".into(),
            title: format!("Execute `{script}`"),
            kind: "execute".into(),
            state: ToolState::Done,
            details: Vec::new(),
            whole: Vec::new(),
            parent: None,
            agent: None,
            args: None,
            purpose: None,
        };
        let row = crate::chat_tools::said(&tool, ToolState::Done);
        assert_eq!(row.object.lines().next(), Some(*title), "{recording} frame {frame}: the row says the line");
        assert_eq!(row.raw.as_deref(), Some(script.trim()), "{recording} frame {frame}: the card keeps the script as it was written");
    }
}
