//! The groups of the menu of a session (`session_menu_group`), which `controls::grouped` draws with one line between two of them: where it is opened, what is done to it, where it goes, what is
//! copied of it, and last, alone, what puts it away. Every group has one to four lines, but the one that lists the person's own groups to move it to (that is a list of choices, one group
//! however many there are).

use super::*;
use crate::workspace::handoff::Carry;

const WHERE_IT_GOES: u8 = 2;

fn every_line() -> Vec<SessionDo> {
    vec![
        SessionDo::Chat,
        SessionDo::Resume,
        SessionDo::Rename,
        SessionDo::Note,
        SessionDo::RemoveNote,
        SessionDo::Pin,
        SessionDo::Move(0),
        SessionDo::MoveNew,
        SessionDo::MoveOut,
        SessionDo::Carry(Carry::Fork),
        SessionDo::Carry(Carry::Door),
        SessionDo::CopyId,
        SessionDo::CopyCommand,
        SessionDo::CopyBranch,
        SessionDo::CopyPull,
        SessionDo::CopyMarkdown,
        SessionDo::Reveal,
        SessionDo::Archive,
        SessionDo::ArchiveOlder,
        SessionDo::Snooze,
        SessionDo::Delete,
    ]
}

#[test]
fn what_puts_a_session_away_stands_last_in_a_group_of_its_own() {
    let lines = every_line();
    let last = lines.iter().map(|what| session_menu_group(*what)).max().expect("lines");
    for what in lines {
        let away = matches!(what, SessionDo::Archive | SessionDo::ArchiveOlder | SessionDo::Snooze | SessionDo::Delete);
        assert_eq!(session_menu_group(what) == last, away, "{what:?}");
    }
}

#[test]
fn every_group_of_the_menu_of_a_session_has_one_to_four_lines_but_the_list_of_places_to_move_it_to() {
    let lines = every_line();
    let last = lines.iter().map(|what| session_menu_group(*what)).max().expect("lines");
    for number in 0..=last {
        let members: Vec<SessionDo> = lines.iter().copied().filter(|what| session_menu_group(*what) == number).collect();
        assert!(!members.is_empty(), "no number is left out: {number}");
        if number != WHERE_IT_GOES {
            assert!(members.len() <= crate::controls::MOST_IN_A_GROUP, "group {number} has {} lines: {members:?}", members.len());
        }
    }
}
