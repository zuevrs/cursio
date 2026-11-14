//! Files let go on a tile: which tiles take them, what the bubble says while they are over a tile, and how their paths stand in the reply.

use super::*;
use std::path::{Path, PathBuf};

fn agent(pane: u32) -> Agent {
    Agent {
        key: (None, pane),
        name: "Codex".to_string(),
        seat: None,
        place: None,
        look: Look::Working,
        message: None,
        task: None,
        activity: None,
        for_secs: 0,
        guessed: false,
        silence: None,
        subagents: Vec::new(),
        mark: crate::mark::Mark::default(),
        outside: None,
        how: None,
        plan: None,
        gone: None,
    }
}

fn paths(names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(PathBuf::from).collect()
}

#[test]
fn a_tile_takes_a_drop_where_its_card_has_a_reply_to_write_the_path_in() {
    assert!(takes_a_drop(&agent(1)));
    let mut waiting = agent(2);
    waiting.look = Look::Waiting;
    assert!(takes_a_drop(&waiting), "an agent that asks takes it too: the reply is under its question");
    let mut outside = agent(3);
    outside.outside = Some(Outside { host: "iTerm".into(), cwd: None, resume: None, quiet_secs: None });
    assert!(!takes_a_drop(&outside), "an agent that runs outside Cursio has a row of buttons and no reply");
    let mut gone = agent(4);
    gone.gone = Some(Gone { last_seen_secs: None, agents: 0, waiting: 0, why: None, stuck: false });
    assert!(!takes_a_drop(&gone), "the entry of a computer that cannot be reached has none either");
    let mut runs = agent(5);
    runs.key = (None, crate::runs_inbox::ENTRY);
    assert!(!takes_a_drop(&runs), "the entry of the schedules' runs lists runs and has no reply");
}

#[test]
fn the_bubble_over_a_tile_that_a_file_is_over_says_what_letting_go_does_in_one_line() {
    let lines = drop_tip_lines();
    assert_eq!(lines.len(), 1, "the lit square says which tile: the bubble says only what a drop does");
    assert_eq!((lines[0].words.as_str(), lines[0].tone), ("Drop it in its reply", TipTone::Plain));
    assert_eq!(DROP_WORDS, "Drop it in its reply");
}

#[test]
fn a_path_with_no_blank_in_it_is_written_as_it_is() {
    assert_eq!(quoted_path(Path::new("/Users/me/Desktop/shot.png")), "/Users/me/Desktop/shot.png");
    assert_eq!(quoted_path(Path::new("/tmp")), "/tmp", "a folder is a path too");
    assert_eq!(quoted_path(Path::new("/tmp/it's.png")), "/tmp/it's.png", "a single quote with no blank is not a reason to quote");
}

#[test]
fn a_name_with_a_space_in_it_is_quoted_so_that_it_is_one_path() {
    assert_eq!(quoted_path(Path::new("/Users/me/Desktop/Screenshot 2026-11-14 at 07.40.png")), "\"/Users/me/Desktop/Screenshot 2026-11-14 at 07.40.png\"");
    assert_eq!(quoted_path(Path::new("/Users/me/My Folder")), "\"/Users/me/My Folder\"", "a folder too");
    assert_eq!(quoted_path(Path::new("/tmp/a\tb.txt")), "\"/tmp/a\tb.txt\"", "another blank is a blank");
}

#[test]
fn a_name_with_a_double_quote_is_put_in_single_quotes_and_one_with_both_marks_the_double_ones() {
    assert_eq!(quoted_path(Path::new("/tmp/the \"one\".png")), "'/tmp/the \"one\".png'");
    assert_eq!(quoted_path(Path::new("/tmp/the \"one's\".png")), "\"/tmp/the \\\"one's\\\".png\"");
}

#[test]
fn the_paths_stand_side_by_side_in_the_one_line_reply_with_a_space_after_the_last() {
    assert_eq!(drop_words(&paths(&["/a/one.png"])).as_deref(), Some("/a/one.png "));
    assert_eq!(drop_words(&paths(&["/a/one.png", "/a/my dir", "/a/two.txt"])).as_deref(), Some("/a/one.png \"/a/my dir\" /a/two.txt "));
    assert_eq!(drop_words(&[]), None, "nothing dropped says nothing");
}

#[test]
fn a_reply_that_has_words_already_does_not_have_the_first_path_run_into_them() {
    let dropped = paths(&["/a/one.png"]);
    assert_eq!(drop_text("", &dropped).as_deref(), Some("/a/one.png "));
    assert_eq!(drop_text("look at ", &dropped).as_deref(), Some("/a/one.png "));
    assert_eq!(drop_text("look at", &dropped).as_deref(), Some(" /a/one.png "));
    assert_eq!(drop_text("look at", &[]), None);
}

#[test]
fn the_bubble_of_a_tile_with_files_over_it_says_what_a_drop_does_and_has_no_key_on_it_and_another_tile_keeps_its_words() {
    let held = [Some(()), Some(())];
    tile_keys_work(&held);
    let head = agent(1);
    let said = tip_of(&head, 0, Some(0), None);
    assert_eq!((said.lines[0].words.as_str(), said.chip.clone()), ("Drop it in its reply", None), "files over it: the drop's words, and no key");
    assert_eq!(said.key, (None, 1));
    // The pointer at rest on another tile, with files over the first: the other has its own words and the key that opens its card.
    let other = tip_of(&head, 1, Some(0), None);
    assert_eq!(other.lines, tip_lines(&head, None));
    assert_eq!(other.chip.as_deref(), Some("\u{2303}\u{2325}2"));
    // No files over any tile: as it always was.
    let rest = tip_of(&head, 0, None, None);
    assert_eq!((rest.lines, rest.chip.as_deref()), (tip_lines(&head, None), Some("\u{2303}\u{2325}1")));
    tile_keys_work::<()>(&[]);
}
