//! A fork after an undo (`fix204` t4, b909): the brief that a Thread hands to the next agent said the files of a turn that was undone were touched, because the
//! files came from the tool calls of the whole conversation and the undo (`Item::Undone`) left no mark on them. The brief now reads the turns as the Thread
//! has them: the tool calls up to the end of a turn belong to the checkpoint that stands under its footer (`Item::Checkpoint`), an undo names that turn
//! (`turn`, `scope`) and takes its files out of the list, and the taking back of the undo (`again`) puts them in. A file that a turn which stands also
//! changed, that the folder says is changed now (`changed`, from git), or that the tool calls after the last checkpoint changed, stays. What an undo
//! restored cannot be told from the items (a turn that was undone in part says only how many files it restored), so a partial undo takes the whole turn out.
//! No agent runs and no folder is read.

use super::*;
use crate::acp::Detail;
use crate::chat::Tool;

fn origin() -> Origin {
    Origin { product: "Claude Code".into(), session: Some("s-1".into()), folder: "/work/proj".into(), branch: Some("main".into()) }
}

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn edit(path: &str) -> Item {
    Item::Tool(Tool {
        id: path.into(),
        title: format!("Edit {path}"),
        kind: "edit".into(),
        state: ToolState::Done,
        details: vec![Detail::File(path.into())],
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    })
}

fn footer() -> Item {
    Item::Footer { how: crate::chat::How::Fine, words: "done".into(), secs: 2 }
}

fn checkpoint(turn: u32, scope: &str) -> Item {
    Item::Checkpoint { turn, scope: scope.into(), root: "/work/proj".into(), files: 1 }
}

fn undone(turn: u32, scope: &str, again: bool) -> Item {
    Item::Undone { turn, scope: scope.into(), again, words: "Undid it".into(), root: "/work/proj".into(), around: None }
}

fn touched(items: &[Item], changed: &[String]) -> Vec<String> {
    Brief::from(&View { origin: origin(), items, changed }).touched
}

#[test]
fn the_files_of_an_undone_turn_are_not_listed_and_those_of_the_turns_that_stand_are() {
    let items = [
        user("one"), edit("src/a.rs"), footer(), checkpoint(1, "all"),
        user("two"), edit("src/b.rs"), footer(), checkpoint(2, "all"),
        undone(2, "all", false),
        user("three"),
    ];
    assert_eq!(touched(&items, &[]), ["src/a.rs"]);
}

#[test]
fn a_turn_that_made_no_checkpoint_is_never_taken_out_by_the_undo_of_the_next() {
    // Checkpoints are told only where they are on: turn 2 has none, so nothing can undo it, and the undo of turn 3 does not carry its files away.
    let items = [
        user("one"), edit("src/a.rs"), footer(), checkpoint(1, "all"),
        user("two"), edit("src/b.rs"), footer(),
        user("three"), edit("src/c.rs"), footer(), checkpoint(3, "all"),
        undone(3, "all", false),
    ];
    assert_eq!(touched(&items, &[]), ["src/a.rs", "src/b.rs"]);
}

#[test]
fn a_file_that_a_turn_which_stands_changed_too_stays_once() {
    let items = [
        user("one"), edit("src/a.rs"), footer(), checkpoint(1, "all"),
        user("two"), edit("src/a.rs"), edit("src/b.rs"), footer(), checkpoint(2, "all"),
        undone(2, "all", false),
    ];
    assert_eq!(touched(&items, &[]), ["src/a.rs"], "b.rs went with turn 2; a.rs was changed by turn 1 as well");
}

#[test]
fn a_file_changed_after_the_last_checkpoint_or_said_changed_by_the_folder_stays() {
    // The turn that is still going has no checkpoint yet: its files are the folder's now, whatever an earlier turn's undo took out.
    let going = [
        user("one"), edit("src/a.rs"), footer(), checkpoint(1, "all"),
        user("two"), edit("src/a.rs"),
        undone(1, "all", false),
    ];
    assert_eq!(touched(&going, &[]), ["src/a.rs"]);
    // And what git says is changed is changed, whatever the items say.
    let items = [user("one"), edit("src/a.rs"), footer(), checkpoint(1, "all"), undone(1, "all", false)];
    assert!(touched(&items, &[]).is_empty());
    assert_eq!(touched(&items, &["src/a.rs".to_string()]), ["src/a.rs"]);
}

#[test]
fn taking_an_undo_back_lists_the_files_again_in_the_order_they_were_first_touched() {
    let items = [
        user("one"), edit("src/a.rs"), footer(), checkpoint(1, "all"),
        user("two"), edit("src/b.rs"), footer(), checkpoint(2, "all"),
        undone(2, "all", false),
    ];
    assert_eq!(touched(&items, &[]), ["src/a.rs"]);
    let mut again = items.to_vec();
    again.push(undone(2, "all", true));
    assert_eq!(touched(&again, &[]), ["src/a.rs", "src/b.rs"]);
    // And undone once more.
    again.push(undone(2, "all", false));
    assert_eq!(touched(&again, &[]), ["src/a.rs"]);
}

#[test]
fn an_undo_names_its_turn_by_its_scope_too_and_a_turn_that_is_not_there_changes_nothing() {
    // The numbers of the turns of two sessions of one Thread are each their own (a switch of agent makes the second): turn 1 of one scope is not turn 1 of the other.
    let items = [
        user("one"), edit("src/a.rs"), footer(), checkpoint(1, "first"),
        user("two"), edit("src/b.rs"), footer(), checkpoint(1, "second"),
        undone(1, "second", false),
    ];
    assert_eq!(touched(&items, &[]), ["src/a.rs"]);
    let other = [user("one"), edit("src/a.rs"), footer(), checkpoint(1, "first"), undone(7, "first", false), undone(1, "elsewhere", false)];
    assert_eq!(touched(&other, &[]), ["src/a.rs"], "an undo of a turn that was never checkpointed here is no news about any file");
}

#[test]
fn a_turn_with_no_footer_before_its_checkpoint_is_still_the_turn_of_its_calls() {
    // A log that was told without the footer's row (an older server's) closes the turn at its checkpoint.
    let items = [user("one"), edit("src/a.rs"), checkpoint(1, "all"), user("two"), edit("src/b.rs"), checkpoint(2, "all"), undone(2, "all", false)];
    assert_eq!(touched(&items, &[]), ["src/a.rs"]);
}

#[test]
fn a_brief_made_of_the_whole_thread_after_an_undo_says_no_touched_file_in_its_words_either() {
    let items = [user("one"), edit("src/lex.rs"), footer(), checkpoint(1, "all"), undone(1, "all", false), user("again")];
    let brief = Brief::from(&View { origin: origin(), items: &items, changed: &[] });
    assert!(brief.touched.is_empty());
    let text = brief.to_markdown(DEFAULT_LIMIT);
    assert!(!text.contains("src/lex.rs"), "the next agent is not told that the file was touched:\n{text}");
}
