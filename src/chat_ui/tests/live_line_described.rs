//! What the live line says while a command goes on and the agent said what it is for (b2311), as data with no window (`window_tests::live_line_purpose` draws it): `Running` and
//! the agent's words where the command line is long or says little, and the command line where it says what it does or where the agent said nothing. The rows say what they
//! said: `command_row_plain` pins that.

use crate::chat::{ChatLog, Event, Tool, ToolState};
use crate::chat_tools::{described_words, says_little_or_much};
use crate::chat_ui::live_line::{facts as facts_of_log, pill_words, words};

const LONG: &str = "find . -name '*.rs' -not -path './target/*' | xargs wc -l | tail -1";

fn command(title: &str) -> Tool {
    Tool { id: "b1".into(), title: title.into(), kind: "execute".into(), state: ToolState::Running, details: Vec::new(), whole: Vec::new(), parent: None, agent: None, args: None, purpose: None }
}

// ---- which command lines say too little or too much -----------------------------------------------------------------------------------

#[test]
fn a_command_line_that_is_long_or_many_lines_or_a_path_or_a_script_or_nothing_says_too_much_or_too_little() {
    for said in [
        LONG,
        "cat <<EOF > notes.md\nhello\nEOF",
        "./scripts/check.sh",
        "/usr/local/bin/tool --all",
        "python3 report.py",
        "python3.12 -m pytest -x",
        "python -c 'print(1)'",
        "bash run.sh",
        "sh -c 'make all'",
        "node build.js",
        "ruby gen.rb",
        "perl -pe 's/a/b/' notes.txt",
        "pwsh -Command Get-Date",
        "",
        "   ",
    ] {
        assert!(says_little_or_much(said), "{said:?} says too much or too little");
    }
}

#[test]
fn a_short_command_that_says_what_it_does_is_said_as_it_is() {
    for said in ["cargo build", "cargo test --locked", "git status", "npm test", "make", "git log --oneline -5", "shellcheck run.sh", "pythonic-tool --all", "pnpm install", "bun test"] {
        assert!(!says_little_or_much(said), "{said:?} says what it does");
    }
}

#[test]
fn a_command_line_of_forty_characters_is_one_line_and_one_of_forty_one_is_not() {
    let forty = format!("cargo test {}", "a".repeat(40 - "cargo test ".len()));
    assert_eq!(forty.chars().count(), 40);
    assert!(!says_little_or_much(&forty));
    assert!(says_little_or_much(&format!("{forty}a")));
    // The characters are counted, not the bytes: forty letters with accents are forty.
    let accents = format!("cargo test {}", "\u{e9}".repeat(40 - "cargo test ".len()));
    assert!(!says_little_or_much(&accents));
    // A command of a megabyte costs no more to ask than one of a line.
    assert!(says_little_or_much(&"x".repeat(1_000_000)));
}

// ---- the words of a command that goes on ----------------------------------------------------------------------------------------------

#[test]
fn a_long_command_with_a_description_is_said_as_running_and_the_description() {
    assert_eq!(described_words(&command(LONG), Some("Count the lines of the Rust files")).as_deref(), Some("Running Count the lines of the Rust files"));
    assert_eq!(described_words(&command("python3 report.py"), Some("  Build the weekly report \n")).as_deref(), Some("Running Build the weekly report"), "a path or a script says little");
    // The title that an agent words with its own verb for the shell round it is the command all the same.
    assert_eq!(described_words(&command(&format!("Run {LONG}")), Some("Count the lines")).as_deref(), Some("Running Count the lines"));
    assert_eq!(described_words(&command(&format!("`{LONG}`")), Some("Count the lines")).as_deref(), Some("Running Count the lines"));
}

#[test]
fn a_command_that_says_what_it_does_or_has_no_description_is_said_by_its_command_line() {
    assert_eq!(described_words(&command("cargo build --release"), Some("Build the binary the e2e run needs")), None, "a short command that says what it does stays as it is");
    assert_eq!(described_words(&command(LONG), None), None, "no description, no words of its own");
    for blank in ["", "   ", "\n\t"] {
        assert_eq!(described_words(&command(LONG), Some(blank)), None, "{blank:?}: the command line is never replaced by nothing");
    }
}

#[test]
fn what_is_said_as_another_verb_or_is_no_command_at_work_keeps_the_words_it_has() {
    let described = Some("Count the lines of the Rust files");
    // A command that only looks is said as what it looks at, however long, and the verb of its own title stays.
    assert_eq!(described_words(&command("cat src/chat_ui/window_tests/live_line_purpose_of_a_long_name.rs"), described), None);
    assert_eq!(described_words(&command("Checking git status and the diff of the last commit"), described), None);
    // A call that is no command, that is not at work, or that a helper makes.
    assert_eq!(described_words(&Tool { kind: "read".into(), title: format!("Read {LONG}"), ..command(LONG) }, described), None);
    assert_eq!(described_words(&Tool { state: ToolState::Done, ..command(LONG) }, described), None);
    assert_eq!(described_words(&Tool { parent: Some("t1".into()), ..command(LONG) }, described), None);
}

// ---- what the line says of a Thread -------------------------------------------------------------------------------------------------

/// A Thread of an agent that is up and at work on a message.
fn at_work() -> ChatLog {
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: None });
    log.apply(Event::User { text: "go".into(), queued: false, files: Vec::new() });
    log.apply(Event::Started);
    log.apply(Event::Working { doing: None, secs: 0 });
    log
}

fn begins(log: &mut ChatLog, id: &str, title: &str, kind: &str) {
    log.apply(Event::ToolBegan { id: id.into(), title: title.into(), kind: kind.into(), parent: None, agent: None, args: None });
}

fn ends(log: &mut ChatLog, id: &str, title: &str) {
    log.apply(Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details: Vec::new(), stopped: false });
}

fn says(log: &ChatLog) -> Option<String> {
    facts_of_log(log, false, None).expect("the line may stand").doing
}

#[test]
fn the_line_says_the_agents_words_for_a_long_command_while_it_runs_and_goes_back_to_the_turns_words_after_it() {
    let mut log = at_work();
    begins(&mut log, "b1", LONG, "execute");
    assert_eq!(says(&log).as_deref(), Some(&format!("Running {LONG}") as &str), "the agent said nothing of it: its command line");
    log.apply(Event::Assigned { id: "b1".into(), text: "Count the lines of the Rust files".into() });
    let line = says(&log);
    assert_eq!(line.as_deref(), Some("Running Count the lines of the Rust files"));
    let shown = words(true, line.as_deref(), 3).expect("the agent is at work");
    assert_eq!((shown.verb.as_str(), shown.rest.as_str()), ("Running", "Count the lines of the Rust files"), "the verb is the verb of a command, and the words are what it is done to");
    ends(&mut log, "b1", LONG);
    assert_eq!(says(&log).as_deref(), Some("Planning next moves"), "a command that ended is no call that goes on, and has no line of what it was for");
}

#[test]
fn a_short_command_that_says_what_it_does_is_said_by_its_command_line_whatever_the_agent_said_it_is_for() {
    let mut log = at_work();
    begins(&mut log, "b1", "cargo build --release", "execute");
    log.apply(Event::Assigned { id: "b1".into(), text: "Build the binary the e2e run needs".into() });
    assert_eq!(says(&log).as_deref(), Some("Running cargo build --release"));
}

#[test]
fn a_command_that_only_looks_keeps_the_words_of_a_look() {
    let mut log = at_work();
    begins(&mut log, "b1", "ls -la src", "execute");
    log.apply(Event::Assigned { id: "b1".into(), text: "List the sources".into() });
    assert_eq!(says(&log).as_deref(), Some("Listing files in src"));
}

// Mended to the new fact (b3194): this was one test with the one above, which pinned that the pill over the field says the command line (`Running {LONG}`) where the row and the line
// say the agent's words. The pill says what the line says.
#[test]
fn the_pill_over_the_field_says_the_agents_words_for_a_long_command_as_the_line_and_the_row_do() {
    let mut log = at_work();
    begins(&mut log, "b1", LONG, "execute");
    assert_eq!(pill_words(&log).as_deref(), Some(&format!("Running {LONG}") as &str), "the agent said nothing of it: its command line");
    log.apply(Event::Assigned { id: "b1".into(), text: "Count the lines of the Rust files".into() });
    assert_eq!(pill_words(&log).as_deref(), Some("Running Count the lines of the Rust files"));
    assert_eq!(pill_words(&log), says(&log), "the pill and the line are one set of words");
    // A command that says what it does keeps its command line, and one that only looks keeps the words of a look, in the pill as in the line.
    for (title, said) in [("cargo build --release", "Build the binary the e2e run needs"), ("ls -la src", "List the sources")] {
        let mut log = at_work();
        begins(&mut log, "b1", title, "execute");
        log.apply(Event::Assigned { id: "b1".into(), text: said.into() });
        assert_eq!(pill_words(&log), says(&log), "{title}");
    }
}

#[test]
fn several_calls_at_once_are_counted_as_they_were_and_never_named_by_one_description() {
    let mut log = at_work();
    begins(&mut log, "b1", LONG, "execute");
    begins(&mut log, "b2", "python3 report.py", "execute");
    log.apply(Event::Assigned { id: "b1".into(), text: "Count the lines".into() });
    log.apply(Event::Assigned { id: "b2".into(), text: "Build the report".into() });
    let line = says(&log).expect("two commands go on");
    assert!(!line.contains("Count the lines") && !line.contains("Build the report"), "{line}");
    // The same two without any description are said as they were said.
    let mut log = at_work();
    begins(&mut log, "b1", LONG, "execute");
    begins(&mut log, "b2", "python3 report.py", "execute");
    assert_eq!(says(&log), Some(line));
}
