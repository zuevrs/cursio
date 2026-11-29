//! Where `Move tab to previous project` and `Move tab to next project` go (`tab_to_project::beside`, b4266): to the project beside the tab's own along the headings of the list, and nowhere
//! past the ends, for the commands do not go round.

use super::sidebar::{TabDo, tab_menu_items, tab_menu_lines, with_move_to_project_line, with_mute_line};
use super::tab_group::{GroupMenu, group_lines};
use super::tab_to_project::{Beside, beside};
use std::path::{Path, PathBuf};

fn projects(names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(PathBuf::from).collect()
}

#[test]
fn the_neighbours_are_the_headings_before_and_after_and_the_ends_are_ends() {
    let order = projects(&["/a", "/b", "/c"]);
    assert_eq!(beside(&order, Some(Path::new("/b")), Beside::Before), Some(&PathBuf::from("/a")));
    assert_eq!(beside(&order, Some(Path::new("/b")), Beside::After), Some(&PathBuf::from("/c")));
    assert_eq!(beside(&order, Some(Path::new("/a")), Beside::Before), None, "the first has none before it: no going round to the last");
    assert_eq!(beside(&order, Some(Path::new("/c")), Beside::After), None, "and the last has none after it: no going round to the first");
}

#[test]
fn a_tab_of_no_project_stands_after_the_last_one() {
    let order = projects(&["/a", "/b"]);
    assert_eq!(beside(&order, None, Beside::Before), Some(&PathBuf::from("/b")), "the last project is the one before it");
    assert_eq!(beside(&order, None, Beside::After), None, "and nothing is after it");
}

#[test]
fn a_project_that_the_list_does_not_hold_has_no_neighbour_and_an_empty_list_has_none_at_all() {
    let order = projects(&["/a", "/b"]);
    assert_eq!(beside(&order, Some(Path::new("/z")), Beside::Before), None);
    assert_eq!(beside(&order, Some(Path::new("/z")), Beside::After), None);
    assert_eq!(beside(&[], None, Beside::Before), None);
    assert_eq!(beside(&[], None, Beside::After), None);
}

fn keys(lines: &[(&'static str, &'static str, TabDo, bool)]) -> Vec<&'static str> {
    lines.iter().map(|(_, key, _, _)| *key).collect()
}

#[test]
fn the_menu_of_a_tab_has_the_line_that_moves_it_to_a_project_only_when_the_window_has_one_to_go_to() {
    for vertical in [true, false] {
        for kept in [false, true] {
            let base = || tab_menu_lines(with_mute_line(tab_menu_items(false, kept, true, vertical), false), vertical, true, true);
            assert_eq!(with_move_to_project_line(base(), false), base(), "no other project: the menu is what it was (vertical {vertical}, kept {kept})");
            let with = with_move_to_project_line(base(), true);
            let names = keys(&with);
            let at = names.iter().position(|key| *key == "move-to-project").expect("the line is there");
            assert_eq!(with[at].2, TabDo::MoveToProject);
            assert_eq!(with.len(), base().len() + 1, "and it is the one line that was added");
            if kept {
                assert_eq!(names[at + 1], "let-go", "it stands before `Let go of project`, which is the other line about where the tab stands");
            } else {
                assert!(matches!(names[at + 1], "fold" | "close"), "with no link to let go of it stands before the lines that close, not among the lines that move");
            }
        }
    }
}

#[test]
fn the_menu_of_chosen_tabs_has_the_line_with_their_count_before_the_line_that_closes_them() {
    let group = GroupMenu { count: 3, muted: false, back: true, forward: true, into_front: 2, to_project: true };
    for by_list in [true, false] {
        let lines = group_lines(&group, by_list);
        let at = lines.iter().position(|(_, key, _, _)| *key == "move-to-project").expect("offered while the window has a project to go to");
        assert_eq!(lines[at].0, "Move 3 tabs to project\u{2026}");
        assert_eq!(lines[at].2, TabDo::MoveToProject);
        assert_eq!(lines[at + 1].1, "close");
        let alone = group_lines(&GroupMenu { to_project: false, ..group.clone() }, by_list);
        assert!(alone.iter().all(|(_, key, _, _)| *key != "move-to-project"), "and not offered without one");
    }
    assert_eq!(group_lines(&GroupMenu { count: 1, ..group }, true).iter().find(|(_, key, _, _)| *key == "move-to-project").map(|line| line.0.as_str()), Some("Move 1 tab to project\u{2026}"));
}

#[test]
fn the_three_commands_and_focus_filter_have_no_key_of_their_own_and_a_row_that_a_person_can_give_one_to() {
    use crate::palette::Command;
    // The table of keys writes no row for them: the Keyboard page makes one for each command of the palette that has none (`keymap/commands.rs`, b3549), under the id of the command's name in the code,
    // with no chord, and a key given to it runs the command as the palette's row does. Rex Beta's Option-Command-F is `Go to files` here, so `Focus filter` takes none.
    for (command, id) in [
        (Command::MoveTabToProject, "move-tab-to-project"),
        (Command::MoveTabToPreviousProject, "move-tab-to-previous-project"),
        (Command::MoveTabToNextProject, "move-tab-to-next-project"),
        (Command::FocusFilter, "focus-filter"),
    ] {
        assert_eq!(command.key_id(), None, "{command:?} has no row written by hand");
        assert_eq!(command.bind_id(), Some(id), "{command:?} is found on the page by the id of its name");
        let row = crate::keymap::table::row_of(id).unwrap_or_else(|| panic!("{id} has a row on the Keyboard page"));
        assert_eq!(row.words, command.title(), "the page says what the palette says");
        assert!(row.rebindable, "{id}: a key can be given");
        assert!(row.default_chords().is_empty(), "{id}: and it has none until then");
        assert_eq!(command.shortcut(), None, "{id}: the palette's row shows no key");
    }
}
