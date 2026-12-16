//! The sheet that takes Cursio off this Mac (`leave.rs`) says what it leaves, before the press and not only after the steps: the places that none of them touches, read from the disk as it is when the
//! sheet opens, and read again once the steps are done. The press itself begins nothing before it is made, the keyboard stands on the side of the sheet that changes nothing (Enter on a sheet that was
//! just opened does not remove anything, and neither does Enter on the first stop of Tab; which stop that is, is read in a window by a script), and what changes while the sheet is open (an agent set up after it was read, a place that
//! was made) is answered by what is read after the steps, not by what the sheet said at first. The machine under the sheet is a stand-in (`leave::stand_in_tests`): nothing is ended, switched off or moved.

use super::leave_sheets::{Room, open_sheet, press_button, said_of, the_environment_says_where_scripts_are, the_room};
use super::*;

/// How many places the sheet says stay, as the dump of the page counts them; none where it says nothing of them.
fn stays_said(cx: &mut TestAppContext, room: &Room) -> Option<usize> {
    let told = said_of(cx, room);
    let line = told.lines().find(|line| line.trim_start().starts_with("stays: "))?;
    line.trim_start().strip_prefix("stays: ")?.split_whitespace().next()?.parse().ok()
}

fn key(cx: &mut TestAppContext, room: &Room, keys: &str) {
    cx.simulate_keystrokes(room.handle, keys);
    cx.run_until_parked();
    drawn(cx, room.handle);
}

#[gpui_kit::test]
fn the_sheet_of_this_mac_says_what_stays_before_the_press_and_the_same_places_stay_after_the_steps(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() || the_environment_says_where_scripts_are() {
        return;
    }
    let room = the_room(cx, Page::About, "leave-stays-before", &["Claude Code"], |_| {});
    open_sheet(cx, &room, Page::About, "leave-mac-open");
    let told = said_of(cx, &room);
    assert!(told.contains("leave sheet") && told.contains("asking"), "the sheet waits for the press: {told}");
    let before = stays_said(cx, &room).unwrap_or_else(|| panic!("the sheet says what stays before it is pressed: {told}"));
    assert!(before > 0, "the places that are not touched are named: {told}");
    assert!(room.record.lines().is_empty(), "nothing was done to read them: {:?}", room.record.lines());
    // What the steps leave is the same list after them, read again from the disk.
    press_button(cx, &room, "leave-go");
    assert_eq!(stays_said(cx, &room), Some(before), "the places that stay are the ones that were said: {}", said_of(cx, &room));
}

#[gpui_kit::test]
fn the_sheet_of_the_agents_leaves_no_place_to_say(cx: &mut TestAppContext) {
    let room = the_room(cx, Page::Agents, "leave-stays-agents", &["Claude Code"], |_| {});
    open_sheet(cx, &room, Page::Agents, "leave-agents-open");
    assert!(said_of(cx, &room).contains("leave sheet"), "{}", said_of(cx, &room));
    assert_eq!(stays_said(cx, &room), None, "it takes out of the agents and leaves the disk of the Mac alone: {}", said_of(cx, &room));
}

#[gpui_kit::test]
fn a_place_that_is_made_while_the_sheet_waits_is_in_the_list_that_is_read_after_the_steps(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() || the_environment_says_where_scripts_are() {
        return;
    }
    let room = the_room(cx, Page::About, "leave-stays-changes", &["Claude Code"], |_| {});
    open_sheet(cx, &room, Page::About, "leave-mac-open");
    let before = stays_said(cx, &room).expect("the sheet says what stays");
    // Cursio's own folder of settings is made while the question is open, as a pane or a window of another process would make it.
    std::fs::create_dir_all(room.home.join(".config").join("cursio")).unwrap();
    std::fs::write(room.home.join(".config").join("cursio").join("config.toml"), "theme = \"dark\"\n").unwrap();
    assert_eq!(stays_said(cx, &room), Some(before), "the sheet said what it read when it opened, and does not change under the eyes of the person");
    press_button(cx, &room, "leave-go");
    let after = stays_said(cx, &room).expect("the places that stay are said again once the steps are done");
    assert!(after >= before, "what was made is in the list that is read after the steps: {before} then {after}");
    assert!(room.home.join(".config").join("cursio").join("config.toml").is_file(), "the steps never touch the settings");
}

#[gpui_kit::test]
fn enter_on_a_sheet_that_was_just_opened_removes_nothing_and_neither_does_enter_on_the_first_stop_of_tab(cx: &mut TestAppContext) {
    let room = the_room(cx, Page::About, "leave-stays-keyboard", &["Claude Code"], |_| {});
    open_sheet(cx, &room, Page::About, "leave-mac-open");
    assert!(said_of(cx, &room).contains("asking"), "{}", said_of(cx, &room));
    key(cx, &room, "enter");
    assert!(said_of(cx, &room).contains("asking") && room.record.lines().is_empty(), "Enter alone is not the yes: {:?} {}", room.record.lines(), said_of(cx, &room));
    // Tab goes to the first stop of the sheet and the Enter that follows presses it: it is never the button that removes, so no step runs.
    key(cx, &room, "tab");
    key(cx, &room, "enter");
    assert!(room.record.lines().is_empty(), "the first stop of Tab is not the button that removes: {:?} {}", room.record.lines(), said_of(cx, &room));
}

#[gpui_kit::test]
fn escape_puts_the_sheet_away_before_the_press_and_nothing_ran(cx: &mut TestAppContext) {
    let room = the_room(cx, Page::About, "leave-stays-escape", &["Claude Code"], |_| {});
    open_sheet(cx, &room, Page::About, "leave-mac-open");
    assert!(said_of(cx, &room).contains("leave sheet"));
    key(cx, &room, "escape");
    assert!(!said_of(cx, &room).contains("leave sheet"), "Escape is the no: {}", said_of(cx, &room));
    assert!(room.record.lines().is_empty(), "{:?}", room.record.lines());
}
