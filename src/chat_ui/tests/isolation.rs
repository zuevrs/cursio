//! The chip that says where the work of a new Thread runs (`isolation`, `design27_new_task_as_a_chip`) as rules and words: when the row over the field has
//! it, what it says and what the menu behind it tells. The chip and its menu drawn are `window_tests/isolation_chip.rs`.

use crate::chat_ui::isolation::{folder_note, kept_line, stands, worktree_note};
use crate::chat_ui::{Isolation, IsolationMaking};

fn project(worktree: bool, base: usize) -> Isolation {
    Isolation {
        project: "alpha".into(),
        worktree,
        bases: vec!["main".into(), "dev".into()],
        base,
        existing: false,
        branches: Vec::new(),
        branch: 0,
        making: None,
        kept_in: Some("~/code/alpha-worktrees".into()),
        fixed: false,
        says_copy: false,
    }
}

#[test]
fn a_pane_with_room_has_the_chip_for_both_ways_and_a_small_one_only_for_what_is_not_the_usual() {
    assert!(stands(&project(false, 0), false) && stands(&project(true, 0), false), "a pane with room draws it whatever is chosen");
    assert!(!stands(&project(false, 0), true), "a Small pane has one line for the folder, the place and the agent: a Thread in the folder itself is what every Thread is");
    assert!(stands(&project(true, 0), true), "a worktree that is chosen is said even there");
    let mut making = project(false, 0);
    making.making = Some(IsolationMaking { words: "Making the worktree".into(), stopping: false, age: std::time::Duration::ZERO, halt: None });
    assert!(stands(&making, true), "and so is a worktree that is being made");
}

#[test]
fn the_chip_says_this_folder_or_new_worktree_and_names_the_branch_that_is_chosen() {
    assert_eq!(project(false, 0).words(), "This folder");
    assert_eq!(project(true, 0).words(), "New worktree");
    assert_eq!(project(true, 1).base_name(), Some("dev"));
    assert_eq!(project(true, 9).base_name(), None, "a place that is not in the list names no branch");
}

#[test]
fn the_notes_of_the_menu_say_where_the_work_ends_up_and_what_the_worktree_is_made_from() {
    assert!(folder_note("alpha").contains("alpha"), "the folder note names the project");
    assert!(worktree_note(Some("main")).contains("main"), "the worktree note names the branch it is made from");
    assert!(!worktree_note(None).contains("main"), "a worktree with no base names none");
}

#[test]
fn the_chip_is_the_way_whatever_the_folder_of_the_copies_is_and_the_menu_says_the_folder_in_a_line_of_its_own() {
    let with = project(true, 0);
    let mut without = project(true, 0);
    without.kept_in = None;
    assert_eq!(with.chip_words(), without.chip_words(), "the place is no part of what the chip says, so a long folder cannot make the chip long");
    assert!(kept_line(with.kept_in.as_deref()).is_some_and(|line| line.contains("~/code/alpha-worktrees")), "the menu says where the copies go");
    assert_eq!(kept_line(None), None, "and says nothing where the config names no whole path");
}

#[test]
fn the_note_needs_its_lines_with_the_air_it_hangs_in_and_is_not_drawn_in_a_room_that_has_less() {
    use crate::chat_states::starters::Room;
    use crate::chat_ui::isolation::{note_fits, note_need};
    // The point that what hangs is set from the block's foot (4), the lines of 24, and the air under the last of them (8): the pane of the layout hunt, 25 points under the
    // block, has no room for even one line. Mended to the new fact: a row of a tool is on a line of 24 since its words are 15 (`rich::TOOL_LINE`, which the note's line is), the
    // lines were 22 and the two needs 34 and 56.
    assert_eq!(note_need(1), 36.0);
    assert_eq!(note_need(2), 60.0);
    assert_eq!(note_need(3) - note_need(2), note_need(2) - note_need(1), "each line costs the same");
    let room = |under: f32| Some(Room { under, line: 438.0 });
    assert!(!note_fits(room(25.0), |_| 1) && !note_fits(room(25.0), |_| 2), "25 points under the block hold no line");
    // What it needs to the point stands, and so does a hair less (the room is read from a box laid out on whole points); more than a hair less does not.
    assert!(note_fits(room(60.0), |_| 2) && note_fits(room(59.5), |_| 2) && !note_fits(room(59.4), |_| 2));
    assert!(note_fits(room(36.0), |_| 1) && !note_fits(room(36.0), |_| 2), "a room that holds one line does not hold two");
    // The lines are asked of the width that the room gives the note.
    let mut asked = None;
    assert!(note_fits(room(100.0), |line| {
        asked = Some(line);
        2
    }));
    assert_eq!(asked, Some(438.0));
    // A pane that has measured nothing yet gives it its room, and the next frame says whether it stays.
    assert!(note_fits(None, |_| panic!("a room that is not known is not asked how many lines")));
}

#[test]
fn a_first_message_is_too_long_by_the_bytes_of_the_command_that_tells_it_and_not_by_the_letters_of_the_field() {
    use crate::chat::{self, Input};
    use crate::chat_ui::isolation::first_message_too_long;
    let limit = crate::ttyio::MOST_SAID / 2;
    let command = |words: &str, files: &[String]| chat::input_command(&Input::Say { text: words.to_string(), files: files.to_vec() }).len();
    // What is left for the words once the command around them is there, and what a letter of each kind weighs in it: a plain one a byte, a line break and a quote two (a backslash
    // and a letter), a Russian capital two (UTF-8), an escape six (`\u001b`). The most of each that goes is told, and one more is not, though it is far fewer than the limit is of letters.
    let room = limit - command("", &[]);
    for (name, letter, weight) in [("a plain letter", "a", 1), ("a line break", "\n", 2), ("a quote", "\"", 2), ("a Russian capital", "\u{41c}", 2), ("an escape", "\u{1b}", 6)] {
        let most = room / weight;
        assert_eq!(command(&letter.repeat(most), &[]), limit - room % weight, "{name} weighs {weight} in the command");
        assert!(!first_message_too_long(&letter.repeat(most), &[]), "{most} of {name} are the most that is told");
        assert!(first_message_too_long(&letter.repeat(most + 1), &[]), "{name} counts for what it becomes in the command, so one more is too long");
    }
    // The paths of the files are in the same command: words that just fit do not with one file more, and files with no words at all are counted as they are.
    let just = "a".repeat(room);
    assert!(!first_message_too_long(&just, &[]));
    assert!(first_message_too_long(&just, &["/tmp/a.png".to_string()]), "a path comes in the command with the words");
    let paths = vec![format!("/tmp/{}", "a".repeat(1000)); 200];
    assert!(first_message_too_long("", &paths), "files alone can be too long");
    assert!(!first_message_too_long("", &paths[..50]), "and a few are not");
    // What is short is told as it always was, with or without files, and so is a message that holds nothing.
    assert!(!first_message_too_long("fix the build", &[]) && !first_message_too_long("fix the build", &["/tmp/a.png".to_string()]));
    assert!(!first_message_too_long("", &["/tmp/a.png".to_string()]) && !first_message_too_long("", &[]));
}

#[test]
fn the_line_of_a_worktree_in_the_making_counts_its_seconds_from_the_clock_of_a_start() {
    use crate::chat_ui::isolation::making_words;
    use crate::wait_ladder::COUNT_AT;
    use std::time::Duration;
    let words = "Making the worktree";
    for age in [Duration::ZERO, Duration::from_secs(1), COUNT_AT - Duration::from_millis(1)] {
        assert_eq!(making_words(words, age), words, "{age:?}: a making that is young says no clock");
    }
    for secs in [COUNT_AT.as_secs(), 7, 59, 61, 3_600] {
        let said = making_words(words, Duration::from_secs(secs));
        assert!(said.starts_with(words) && said.contains(&crate::elapsed::took_secs(secs)), "{secs} s: {said}");
    }
    // The words of a Cancel that waits for git keep their clock too: the wait is the same wait.
    assert!(making_words("Stopping once git is done", Duration::from_secs(20)).contains(&crate::elapsed::took_secs(20)));
}
