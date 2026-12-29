//! What the fold line counts a command as (b1814): a command that only looks is the read, the listing or the search that its row says it is (`chat_tools::said`), so a turn
//! that said `ran 7 commands` over rows that said `Read`, `Listed` and `Searched` says `explored 3 files, 2 searches, ran 2 commands`. A command that did not go well is the
//! command that ran, as its row says, and so is every command that does more than look.

use super::*;
use crate::acp::Detail;
use crate::chat::{Tool, ToolState};

fn command(title: &str, state: ToolState, details: Vec<Detail>) -> Tool {
    Tool { id: "c".into(), title: title.into(), kind: "execute".into(), state, details, whole: Vec::new(), parent: None, agent: None, args: None, purpose: None }
}

fn counted(commands: &[&str]) -> Tally {
    let mut tally = Tally::default();
    for title in commands {
        count_tool(&mut tally, &command(title, ToolState::Done, Vec::new()));
    }
    tally
}

#[test]
fn a_command_that_only_looks_is_counted_as_what_it_looks_at_and_not_as_a_run() {
    let tally = counted(&[
        "/bin/zsh -lc 'cat src/main.rs'",
        "sed -n '10,40p' src/chat.rs",
        "/bin/zsh -lc 'ls src'",
        "/bin/zsh -lc 'cd /w && rg -n \"fn main\" src'",
        "/bin/zsh -lc 'cd /w && cargo test'",
        "Run cargo build",
    ]);
    assert_eq!((tally.read, tally.searched, tally.ran), (2, 2, 2), "two files read, a listing and a search, and the two commands that do more than look");
    assert_eq!(tally.words(), "Explored 2 files, 2 searches, ran 2 commands");
}

#[test]
fn a_look_that_did_not_go_well_is_the_command_that_ran_as_its_row_says_it() {
    // `rg` ends with 1 when it finds nothing, and a `cat` of a file that is not there ends with 1 too: the row says the command that ran, so the count does.
    for (state, details) in [(ToolState::Failed, Vec::new()), (ToolState::Done, vec![Detail::Output("no such file".into()), Detail::Exit(1)])] {
        let mut tally = Tally::default();
        count_tool(&mut tally, &command("/bin/zsh -lc 'rg nothing src'", state, details));
        assert_eq!((tally.searched, tally.ran, tally.failed), (0, 1, 1), "{state:?}");
    }
    // A look that is still at work is a look, as its row says (`Reading`).
    let mut tally = Tally::default();
    count_tool(&mut tally, &command("cat a.rs", ToolState::Running, Vec::new()));
    assert_eq!((tally.read, tally.ran), (1, 0));
}

#[test]
fn a_script_a_pipe_a_flag_that_does_more_than_look_and_a_tool_of_another_kind_are_counted_as_they_were() {
    let tally = counted(&["cat a.rs | wc -l", "sed -i s/a/b/ a.rs", "tail -f log.txt", "cat", "cargo test"]);
    assert_eq!((tally.read, tally.searched, tally.ran), (0, 0, 5));
    // The tool of an agent that reads is a read, whatever its title says.
    let mut tally = Tally::default();
    let mut read = command("cat src/a.rs", ToolState::Done, Vec::new());
    read.kind = "read".into();
    count_tool(&mut tally, &read);
    assert_eq!((tally.read, tally.ran), (1, 0));
}
