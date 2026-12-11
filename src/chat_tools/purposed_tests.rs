//! What the row of a command says where its agent said what it is for (his A1038a): the verb of a command and the agent's words in the place of the command line, which goes to
//! the card that the row opens to, whole. A call whose agent said nothing is worded as it always was (`command_looks_tests`). The window's drawing of both is in
//! `window_tests/command_card.rs`.

use super::*;

fn call(title: &str, kind: &str, purpose: Option<&str>) -> Tool {
    Tool {
        id: "1".into(),
        title: title.into(),
        kind: kind.into(),
        state: ToolState::Done,
        details: Vec::new(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: purpose.map(str::to_string),
    }
}

#[test]
fn a_command_with_its_agents_words_says_them_after_the_verb_of_its_state_and_keeps_the_command_for_its_card() {
    let tool = call("Run cargo build --release", "execute", Some("Build the binary the e2e run needs"));
    // Mended to the new fact: a command that was stopped says `Stopped`, not the plain `Run` that read as one that had finished.
    for (state, verb) in [(ToolState::Running, "Running"), (ToolState::Stopped, "Stopped"), (ToolState::Done, "Ran"), (ToolState::Failed, "Ran")] {
        let row = purposed(&tool, state).expect("a command that has words says them");
        assert_eq!((row.verb.as_str(), row.object.as_str()), (verb, "Build the binary the e2e run needs"), "{state:?}");
        assert_eq!(row.raw.as_deref(), Some("cargo build --release"), "the command, without the verb that its title began with, is what the card opens to ({state:?})");
        assert_eq!(row.looks, None);
    }
}

#[test]
fn the_words_win_over_what_a_command_that_only_looks_would_say_and_the_command_stays_whole_for_the_card() {
    let command = "/bin/zsh -lc 'cd /w && cat src/main.rs'";
    let tool = call(command, "execute", Some("Show the entry point"));
    let plain = said(&tool, ToolState::Done);
    assert_eq!((plain.verb.as_str(), plain.looks), ("Read", Some(Looks::Read)), "without the words the row is the read of its file");
    let row = purposed(&tool, ToolState::Done).unwrap();
    assert_eq!((row.verb.as_str(), row.object.as_str(), row.looks), ("Ran", "Show the entry point", None));
    assert_eq!(row.raw.as_deref(), Some(command), "the shell and the folder are in the card: it is the command as the agent worded it, whole");
}

#[test]
fn a_call_that_has_no_words_or_is_no_command_is_worded_as_it_was() {
    assert!(purposed(&call("Run ls", "execute", None), ToolState::Done).is_none(), "no words, no change");
    assert!(purposed(&call("Run ls", "execute", Some("  \n ")), ToolState::Done).is_none(), "words of space are none");
    assert!(purposed(&call("Read src/main.rs", "read", Some("Reads the entry point")), ToolState::Done).is_none(), "only a command has words in its row");
    assert!(purposed(&call("mcp__github__search_issues", "other", Some("Searches")), ToolState::Done).is_none());
}

#[test]
fn a_title_that_is_the_agents_own_words_is_no_command_for_the_card() {
    // A title that has a verb of its own (`Checking git status`) is words, not the command line; the card has no line of the shell to show.
    let tool = call("Checking git status", "execute", Some("See what changed"));
    assert_eq!(written(&tool), "");
    assert_eq!(purposed(&tool, ToolState::Done).unwrap().raw, None);
    // And a title that is only the command, with backticks as an adapter puts them, with a verb or without.
    assert_eq!(written(&call("`cargo test`", "execute", None)), "cargo test");
    assert_eq!(written(&call("$ cargo test", "execute", None)), "cargo test");
    assert_eq!(written(&call("Bash: cargo test", "execute", None)), "cargo test", "the name of the tool before the command is not part of it");
}

#[test]
fn the_live_line_says_the_words_of_a_command_at_work_only_where_the_row_does_not() {
    // The live line asks `described_words`, and with the words that the call itself carries (`Tool::purpose`).
    let mut tool = call("python3 build.py", "execute", Some("Build the pages"));
    tool.state = ToolState::Running;
    assert_eq!(described_words(&tool, tool.purpose.as_deref()).as_deref(), Some("Running Build the pages"));
    tool.state = ToolState::Done;
    assert_eq!(described_words(&tool, tool.purpose.as_deref()), None, "a command that is over is not at work");
}

#[test]
fn the_agents_run_that_the_verb_says_already_is_cut_and_the_first_letter_is_a_capital() {
    // Cursor's line is `Ran` and the agent's words after it, with a `Run` at their start (which the verb says already) cut and a capital letter where they begin.
    for (said, row) in [
        ("Run the four scripts", "The four scripts"),
        ("run the tests", "The tests"),
        ("RUN the tests", "The tests"),
        ("  Run  two spaces  ", "Two spaces"),
        ("count the lines", "Count the lines"),
        ("Build the binary", "Build the binary"),
        ("Run", "Run"),
        ("Running the build", "Running the build"),
        ("\u{e9}cho the words", "\u{c9}cho the words"),
    ] {
        assert_eq!(purpose_words(said), row, "{said:?}");
    }
    let tool = call("Run cargo test", "execute", Some("Run the tests"));
    for (state, verb) in [(ToolState::Running, "Running"), (ToolState::Stopped, "Stopped"), (ToolState::Done, "Ran")] {
        let row = purposed(&tool, state).unwrap();
        assert_eq!((row.verb.as_str(), row.object.as_str()), (verb, "The tests"), "the row says the words so ({state:?})");
    }
}
