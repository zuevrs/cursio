//! The row of a command that only looks, and of one that is sent through a shell (b1665): `/bin/zsh -lc 'cat src/main.rs'` is `Read` and the file,
//! and `/bin/zsh -lc 'cd /w && cargo test'` is `Ran cargo test`; the command as it was worded is kept for the card that the row opens to. The logic
//! of what a command only looks at is in `activity/inspect_tests.rs`; the window's drawing of it is in `window_tests/command_looks.rs`.

use super::*;

fn call(title: &str, state: ToolState, details: Vec<Detail>) -> Tool {
    Tool { id: "1".into(), title: title.into(), kind: "execute".into(), state, details, whole: Vec::new(), parent: None, agent: None, args: None, purpose: None }
}

fn said_of(title: &str, state: ToolState) -> Said {
    said(&call(title, state, Vec::new()), state)
}

#[test]
fn a_cat_through_the_shell_is_a_read_of_its_file_and_keeps_its_command() {
    let wrapped = "/bin/zsh -lc 'cat src/main.rs'";
    let row = said_of(wrapped, ToolState::Done);
    assert_eq!((row.verb.as_str(), row.object.as_str(), row.looks), ("Read", "src/main.rs", Some(Looks::Read)));
    assert_eq!(row.raw.as_deref(), Some(wrapped), "the command as the agent worded it is what the card opens to");
    assert_eq!(said_of(wrapped, ToolState::Running).verb, "Reading");
    assert_eq!(said_of(wrapped, ToolState::Stopped).verb, "Read", "a read that was stopped is a read, as the row of the agent's own read says it");
    // The agent's own words for the verb of a command are not part of it.
    assert_eq!(words(&call("Bash: cat src/main.rs", ToolState::Done, Vec::new()), ToolState::Done), ("Read".into(), "src/main.rs".into()));
}

#[test]
fn a_listing_and_a_search_are_listed_and_searched() {
    let ls = said_of("/bin/zsh -lc 'ls'", ToolState::Done);
    assert_eq!((ls.verb.as_str(), ls.object.as_str(), ls.looks), ("Listed", "files", Some(Looks::List)));
    assert_eq!(ls.raw.as_deref(), Some("/bin/zsh -lc 'ls'"));
    assert_eq!(said_of("ls -la src", ToolState::Done).object, "files in src");
    assert_eq!(said_of("ls -la src", ToolState::Running).verb, "Listing");
    assert_eq!(said_of("ls -la src", ToolState::Stopped).verb, "List");
    let rg = said_of("/bin/zsh -lc 'cd /w && rg -n \"fn main\" src'", ToolState::Done);
    assert_eq!((rg.verb.as_str(), rg.object.as_str(), rg.looks), ("Searched", "fn main in src", Some(Looks::Search)));
    assert_eq!(rg.raw.as_deref(), Some("/bin/zsh -lc 'cd /w && rg -n \"fn main\" src'"));
    assert_eq!(said_of("rg TODO", ToolState::Running).verb, "Searching");
    assert_eq!(said_of("rg TODO", ToolState::Stopped).verb, "Search");
}

#[test]
fn a_command_that_did_not_go_well_is_said_as_the_command_that_ran() {
    let wrapped = "/bin/zsh -lc 'cat missing.txt'";
    let failed = said_of(wrapped, ToolState::Failed);
    assert_eq!((failed.verb.as_str(), failed.object.as_str(), failed.looks), ("Ran", "cat missing.txt", None));
    assert_eq!(failed.raw.as_deref(), Some(wrapped), "the shell is still taken away");
    // The agent says that it went well and it ended with a code: that is what the row says too (OpenCode words an rg that found nothing so).
    let coded = call("rg nothing src", ToolState::Done, vec![Detail::Exit(1)]);
    assert_eq!(words(&coded, ToolState::Done), ("Ran".into(), "rg nothing src".into()));
    let fine = call("rg nothing src", ToolState::Done, vec![Detail::Exit(0)]);
    assert_eq!(words(&fine, ToolState::Done), ("Searched".into(), "nothing in src".into()));
}

#[test]
fn a_wrapped_command_that_does_more_than_look_is_said_without_its_shell_and_keeps_it() {
    let wrapped = "/bin/zsh -lc 'cd /Users/me/p && cargo test --release'";
    let row = said_of(wrapped, ToolState::Done);
    assert_eq!((row.verb.as_str(), row.object.as_str(), row.looks), ("Ran", "cargo test --release", None));
    assert_eq!(row.raw.as_deref(), Some(wrapped));
    assert_eq!(said_of(wrapped, ToolState::Running).verb, "Running");
    assert_eq!(said_of("cd /w && ls | wc -l", ToolState::Done).object, "ls | wc -l", "a pipe is a script: it is said as the command, and not as a listing");
    assert_eq!(said_of("cd /w && ls | wc -l", ToolState::Done).looks, None);
}

#[test]
fn a_command_that_is_said_as_it_was_worded_has_nothing_to_keep() {
    for title in ["cargo test --release", "Run cargo build", "`cargo test`", "Bash: git status -sb", "./scripts/run.sh"] {
        let row = said_of(title, ToolState::Done);
        assert_eq!((row.looks, row.raw), (None, None), "{title}");
    }
    // A title of words is the agent's own, not a command: no line of the shell is kept for it, and what it says is not read as one.
    let row = said_of("Listing files in src/", ToolState::Done);
    assert_eq!((row.verb.as_str(), row.object.as_str(), row.looks, row.raw), ("Listing", "files in src/", None, None));
}

#[test]
fn only_a_command_is_read_as_one() {
    let mut tool = call("cat src/main.rs", ToolState::Done, Vec::new());
    tool.kind = "read".into();
    // Mended to the new fact: `chat_tools::looks`, which asked the kind first and the row after it, had one user, the picture of the row (`rich::mark`), and the pictures are
    // gone with the rows' icon slot (b2486); the row says it, and the pin is what it always was.
    assert_eq!(said(&tool, ToolState::Done).looks, None);
    assert_eq!(said(&tool, ToolState::Done).raw, None);
    tool.kind = "execute".into();
    assert_eq!(said(&tool, ToolState::Done).looks, Some(Looks::Read));
}
