//! The find bar over the rows that are no one's message but draw words that can be read: the closing line of a turn that failed or was stopped, what a turn did in git, the commands that `/help`
//! lists and the line that says how many files a turn kept. Each is looked in by the words that it draws, and the end of a turn that went well, which draws none, finds nothing.
use super::*;
use crate::chat::{CiLine, GitCard, GitRow, HelpCard, HelpRow, How, Pull, PullState};
use crate::gitops::turn::{Made, Turn};

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn footer(how: How, words: &str, secs: u64) -> Item {
    Item::Footer { how, words: words.into(), secs }
}

fn made(short: &str, subject: &str) -> Made {
    Made { oid: short.repeat(6), short: short.to_string(), subject: subject.to_string(), files: 2, added: 4, removed: 1 }
}

fn turn_of(commits: Vec<Made>, more: usize, pull: Option<Pull>, rejected: Option<&str>) -> Item {
    let card = GitCard {
        root: "/work/app".into(),
        branch: Some("alpha".into()),
        turn: Turn { branch: Some("alpha".into()), commits, more, files: 4, added: 133, removed: 1 },
        pull,
        pushing: false,
        rejected: rejected.map(str::to_string),
    };
    Item::Git(Box::new(GitRow::Turn(card)))
}

#[test]
fn the_closing_line_of_a_turn_that_failed_is_found_by_the_sentence_it_draws_and_by_what_the_program_said() {
    let said = "the zebra at atlas-17 fell over";
    let items = vec![user("run it"), footer(How::Failed, said, 192), footer(How::Fine, "done", 4)];
    let drawn = crate::chat_states::plain_error_for(said, None, None, crate::limits::now()).line;
    assert!(!drawn.trim().is_empty());
    assert_eq!(matches(&items, &drawn), vec![1], "the sentence of the line, as it is drawn");
    assert_eq!(matches(&items, "atlas-17"), vec![1], "what the program said, which the line keeps behind its more where it words the cause its own way");
    assert!(matches(&items, "done").is_empty(), "the end of a turn that went well draws no closing line");
}

#[test]
fn the_closing_line_of_a_turn_that_was_stopped_is_found_by_what_stopped_it() {
    let items = vec![user("run it"), footer(How::Stopped, "stopped: out of output tokens", 75), user("go on")];
    assert_eq!(matches(&items, "out of output tokens"), vec![1]);
    let drawn = crate::chat_states::stopped_line_words_after("stopped: out of output tokens", 75);
    assert_eq!(matches(&items, &drawn), vec![1], "and the whole line, with the time that the turn ran");
}

#[test]
fn what_a_turn_did_in_git_is_found_by_the_words_of_its_card_and_a_line_of_checks_that_is_hidden_is_not() {
    let pull = Pull { number: 37, title: "Fix the parser span".into(), state: PullState::Open, url: "https://example.test/pull/37".into() };
    let one = turn_of(vec![made("3f9a2c1", "Repair the tokenizer")], 0, Some(pull), Some("remote hung up"));
    let several = turn_of(vec![made("8d5f74b", "Add the loader"), made("1c2d3e4", "Drop the cache")], 0, None, None);
    let checks = |hidden: bool| Item::Git(Box::new(GitRow::Ci(CiLine { root: "/work/app".into(), number: 37, sha: "9ab8c7d".into(), total: 14, failed: 2, at: 0, hidden })));
    let items = vec![user("ship it"), one, several, checks(false), checks(true)];
    assert_eq!(matches(&items, "repair the tokenizer"), vec![1], "the subject of the commit");
    assert_eq!(matches(&items, "3f9a2c1"), vec![1], "the hash of a single commit");
    assert_eq!(matches(&items, "fix the parser span"), vec![1], "the pull request's title");
    assert_eq!(matches(&items, "remote hung up"), vec![1], "why a push was refused");
    assert_eq!(matches(&items, "drop the cache"), vec![2], "each subject of a card with several commits");
    assert_eq!(matches(&items, "9ab8c7d"), vec![3], "the hash that its checks ran at; the line that the setting hides has no row to find it in");
}

#[test]
fn the_commands_that_help_lists_are_found_by_their_names_and_by_what_they_say_of_themselves() {
    let row = |name: &str, note: &str| HelpRow { name: name.into(), note: note.into() };
    let help = HelpCard {
        who: "Claude Code".into(),
        window: vec![row("/compact", "Squeeze the Thread into a short one")],
        agent: vec![row("/zebra", "Count the stripes of the herd")],
    };
    let items = vec![user("what can I do"), Item::Help(Box::new(help))];
    assert_eq!(matches(&items, "/zebra"), vec![1], "the name of a command");
    assert_eq!(matches(&items, "stripes of the herd"), vec![1], "what a command says of itself");
    assert_eq!(matches(&items, "squeeze"), vec![1], "a command of the window's part");
    assert!(matches(&items, "quagga").is_empty());
}

#[test]
fn the_line_that_says_how_many_files_a_turn_kept_is_found_by_the_words_it_draws() {
    let kept = |files: usize| Item::Checkpoint { turn: 1, scope: "chat-s1".into(), root: "/work/app".into(), files };
    let items = vec![user("edit them"), kept(3), kept(0)];
    let drawn = crate::chat_checkpoint::row_words(3);
    assert!(!drawn.is_empty());
    assert_eq!(matches(&items, &drawn), vec![1], "a turn that kept three files");
    assert!(crate::chat_checkpoint::row_words(0).is_empty(), "a turn that changed none says nothing, and so finds nothing");
}
