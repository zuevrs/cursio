//! The sheet that takes Cursio off a PC (`leave.rs`, `uninstall/pc.rs`), in GPUI's test platform: `Remove Cursio from this PC…` in About runs the same steps as the Mac's and ends with one button
//! that does what the copy that runs came as: the uninstaller that Windows Setup left, the folder of an unpacked zip to the Recycle Bin once the program has ended, or, where the folder holds
//! more than Cursio's own, nothing that moves, only the folder shown. A line over the button says which of them it is before the button is pressed. The machine under the sheet is a stand-in
//! (`leave::stand_in_tests`) that says how this copy came and records what it is asked to start: no test ends a real server, starts an uninstaller, moves a folder or opens Explorer.
//! The tests of a window are the Mac's on every system, so each of these says it runs as a PC (`as_a_pc`), and reads the sheet in a PC's words.

use super::agent_list::home_of;
use super::leave_sheets::{Room, count_quit_and_end, open_sheet, press_button, said_of, the_environment_says_where_scripts_are, the_room};
use super::*;
use crate::testkit::pc_keys::as_a_pc;
use crate::uninstall::pc::Leaving;
use agents_page::Places;
use leave::stand_in_tests::{Stand, tree};
use std::path::Path;

/// A window on About with no agent that has anything, the stand-in as `tune` leaves it, and the sheet of the PC pressed to its end: what it says and what the stand-in was asked is read from
/// the returned room.
fn pressed_to_the_end(cx: &mut TestAppContext, name: &str, tune: impl FnOnce(&mut Stand)) -> Room {
    let room = the_room(cx, Page::About, name, &[], tune);
    open_sheet(cx, &room, Page::About, "leave-mac-open");
    press_button(cx, &room, "leave-go");
    room
}

/// The lines of the window's dump that are the open sheet's: its first line and the lines indented under it. The page behind it says what it says, in its own words.
fn the_sheet_in(seen: &str) -> String {
    let mut lines = seen.lines().skip_while(|line| !line.starts_with("  leave sheet:"));
    let first = lines.next().unwrap_or_default().to_string();
    std::iter::once(first).chain(lines.take_while(|line| line.starts_with("    ")).map(str::to_string)).collect::<Vec<_>>().join("\n")
}

/// The lines of the open sheet that tell what the card says over its one button and on it.
fn over_the_button(seen: &str) -> String {
    the_sheet_in(seen).lines().map(str::trim_start).filter(|line| line.starts_with("over the button:") || line.starts_with("button:")).collect::<Vec<_>>().join("\n")
}

/// The words of a Mac that a card of a PC never says, found in `words` once the places that it names are taken out of them.
fn mac_words_in(words: &str, places: &[&Path]) -> Vec<&'static str> {
    let mut plain = words.to_string();
    for place in places {
        plain = plain.replace(&place.display().to_string(), "<place>");
    }
    ["Trash", "Finder", "Mac", "Applications"].into_iter().filter(|word| plain.contains(word)).collect()
}

// ---- the row ---------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_row_of_a_pc_is_found_and_drawn_in_the_words_of_a_pc(cx: &mut TestAppContext) {
    as_a_pc(|| {
        let (_guard, handle, view) = settings_window(cx, Page::About, &Config::default());
        let about = cx.update(|cx| view.read(cx).searchable_of(Page::About));
        // The name of a row is few words (`calm.rs`), so the row says `Remove from PC` where the window is a PC's, and the sheet that it opens says it in full (`Which::Mac.title()`).
        let row = about.iter().find(|row| row.0 == leave::mac_title()).expect("the page lists the row for a search, on a PC as on a Mac");
        assert_eq!(row.0, "Remove from PC", "the title of the row is a PC's");
        assert_eq!(row.3, Some(about_page::MORE_ID), "behind `More`, as on a Mac");
        assert!(row.1.contains("this PC") && mac_words_in(&row.1, &[]).is_empty(), "the line under the row is a PC's: {}", row.1);
        assert!(row.2.contains("recycle") && row.2.contains("uninstaller") && !row.2.contains("trash"), "a search finds it by what a PC calls things: {}", row.2);
        assert!(!drawn(cx, handle).has("leave-mac-open"), "the button of the row is behind `More`, shut at rest");
        super::agent_list::scrolled_to(cx, handle, &view, "settings-advanced-about-more");
        click(cx, handle, "settings-advanced-about-more");
        assert!(drawn(cx, handle).has("leave-mac-open"), "and on the page once `More` is open");
    });
}

// ---- the sheet, state by state ---------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_sheet_of_a_pc_asks_in_the_words_of_a_pc_and_changes_nothing_while_it_asks(cx: &mut TestAppContext) {
    as_a_pc(|| {
        if the_environment_says_where_scripts_are() {
            return;
        }
        let room = the_room(cx, Page::About, "leave-pc-asks", &[], |_| {});
        let before = tree(&room.home);
        open_sheet(cx, &room, Page::About, "leave-mac-open");
        let seen = said_of(cx, &room);
        assert!(seen.contains("leave sheet: mac, asking"), "{seen}");
        assert!(seen.contains("lead: This takes Cursio out of your agents and off this PC"), "{seen}");
        assert_eq!(mac_words_in(&the_sheet_in(&seen), &[room.home.as_path()]), Vec::<&str>::new(), "{seen}");
        assert_eq!(tree(&room.home), before, "nothing is changed while the sheet asks");
        assert!(room.record.lines().is_empty());
        assert!(drawn(cx, room.handle).has("leave-go"), "the steps after the agents are the sheet's whether or not an agent has anything");
    });
}

#[gpui_kit::test]
fn an_agent_whose_hooks_cursio_does_not_set_up_on_a_pc_is_not_one_that_has_something_to_take_out_and_no_step_fails_on_it(cx: &mut TestAppContext) {
    as_a_pc(|| {
        if the_environment_says_where_scripts_are() {
            return;
        }
        let room = pressed_to_the_end(cx, "leave-pc-no-hooks", |stand| stand.install = Leaving::Folder(stand.home.join("Programs").join("Cursio")));
        let seen = the_sheet_in(&said_of(cx, &room));
        assert!(seen.contains("leave sheet: mac, done"), "{seen}");
        assert!(!seen.contains("    has "), "no agent has anything of Cursio's in a home with nothing in it: {seen}");
        assert!(!seen.contains("failed") && !seen.contains("not out"), "{seen}");
    });
}

#[gpui_kit::test]
fn a_copy_that_came_with_setup_says_so_over_its_one_button_which_quits_and_starts_the_uninstaller(cx: &mut TestAppContext) {
    as_a_pc(|| {
        if the_environment_says_where_scripts_are() {
            return;
        }
        let room = the_room(cx, Page::About, "leave-pc-setup", &[], |stand| stand.install = Leaving::Setup(stand.home.join("Programs").join("Cursio").join("unins000.exe")));
        let uninstaller = room.home.join("Programs").join("Cursio").join("unins000.exe");
        let quits = count_quit_and_end(cx, &room.view);
        open_sheet(cx, &room, Page::About, "leave-mac-open");
        press_button(cx, &room, "leave-go");
        let seen = said_of(cx, &room);
        assert!(seen.contains("leave sheet: mac, done"), "{seen}");
        assert!(seen.contains(&format!("last: start the uninstaller {}", uninstaller.display())), "{seen}");
        let words = over_the_button(&seen);
        assert!(words.contains("It came with Setup") && words.contains("starts the uninstaller"), "the line says which of the two this is: {words}");
        assert!(words.contains("button: Quit and start the uninstaller"), "{words}");
        assert_eq!(mac_words_in(&words, &[room.home.as_path()]), Vec::<&str>::new(), "{words}");
        let boxes = drawn(cx, room.handle);
        assert!(boxes.has("leave-finish") && !boxes.has("leave-go"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
        assert_eq!(*quits.borrow(), 0, "the window is still open: the person has the last word");
        assert!(room.record.of("uninstaller").is_empty(), "nothing is started before the button is pressed");
        press_button(cx, &room, "leave-finish");
        assert_eq!(room.record.of("uninstaller"), [uninstaller.display().to_string()], "the uninstaller is started by the one seam, and only here");
        assert!(room.record.of("recycle").is_empty() && room.record.of("trash").is_empty() && room.record.of("show").is_empty());
        assert_eq!(*quits.borrow(), 1, "the window is asked to quit and end the panes once");
    });
}

#[gpui_kit::test]
fn a_copy_that_was_unpacked_from_a_zip_says_so_with_its_folder_and_its_button_quits_and_moves_the_folder_after_the_program_has_ended(cx: &mut TestAppContext) {
    as_a_pc(|| {
        if the_environment_says_where_scripts_are() {
            return;
        }
        let room = the_room(cx, Page::About, "leave-pc-zip", &[], |stand| stand.install = Leaving::Folder(stand.home.join("Programs").join("Cursio")));
        let folder = room.home.join("Programs").join("Cursio");
        let quits = count_quit_and_end(cx, &room.view);
        open_sheet(cx, &room, Page::About, "leave-mac-open");
        press_button(cx, &room, "leave-go");
        let seen = said_of(cx, &room);
        assert!(seen.contains(&format!("last: move {} to the Recycle Bin after quitting", folder.display())), "{seen}");
        let words = over_the_button(&seen);
        assert!(words.contains("unpacked from a zip") && words.contains(&folder.display().to_string()) && words.contains("Recycle Bin"), "the line says which of the two this is: {words}");
        assert!(words.contains("button: Quit and move Cursio to the Recycle Bin"), "{words}");
        assert!(!words.contains("Setup") && !words.contains("uninstaller"), "it is the other of the two: {words}");
        assert_eq!(mac_words_in(&words, &[room.home.as_path()]), Vec::<&str>::new(), "{words}");
        assert_eq!(*quits.borrow(), 0);
        press_button(cx, &room, "leave-finish");
        assert_eq!(room.record.of("recycle"), [folder.display().to_string()], "the helper is started by the one seam, and only here");
        assert!(room.record.of("uninstaller").is_empty() && room.record.of("trash").is_empty() && room.record.of("show").is_empty());
        assert_eq!(*quits.borrow(), 1, "the window is asked to quit and end the panes once");
    });
}

#[gpui_kit::test]
fn a_folder_that_holds_more_than_cursios_own_is_shown_in_explorer_and_never_moved(cx: &mut TestAppContext) {
    as_a_pc(|| {
        if the_environment_says_where_scripts_are() {
            return;
        }
        let room = the_room(cx, Page::About, "leave-pc-downloads", &[], |stand| stand.install = Leaving::Shared(stand.home.join("Downloads")));
        let folder = room.home.join("Downloads");
        let quits = count_quit_and_end(cx, &room.view);
        open_sheet(cx, &room, Page::About, "leave-mac-open");
        press_button(cx, &room, "leave-go");
        let seen = said_of(cx, &room);
        assert!(seen.contains(&format!("last: show {} in Explorer", folder.display())), "{seen}");
        let words = over_the_button(&seen);
        assert!(words.contains("holds more than Cursio's own files") && words.contains("button: Show in Explorer"), "{words}");
        assert_eq!(mac_words_in(&words, &[room.home.as_path()]), Vec::<&str>::new(), "{words}");
        press_button(cx, &room, "leave-finish");
        assert_eq!(room.record.of("show"), [folder.display().to_string()]);
        assert!(room.record.of("recycle").is_empty() && room.record.of("uninstaller").is_empty() && room.record.of("trash").is_empty());
        assert_eq!(*quits.borrow(), 0, "a folder that is not Cursio's alone is not moved, and the window stays");
        assert!(said_of(cx, &room).contains("leave sheet: mac, done"), "the sheet stays, for the person to put away");
    });
}

#[gpui_kit::test]
fn a_program_that_does_not_run_from_an_install_has_nothing_to_take_away_and_its_button_puts_the_sheet_away(cx: &mut TestAppContext) {
    as_a_pc(|| {
        if the_environment_says_where_scripts_are() {
            return;
        }
        let room = the_room(cx, Page::About, "leave-pc-no-install", &[], |_| {});
        open_sheet(cx, &room, Page::About, "leave-mac-open");
        press_button(cx, &room, "leave-go");
        let seen = said_of(cx, &room);
        assert!(seen.contains("last: no app"), "{seen}");
        let words = over_the_button(&seen);
        assert!(words.contains("does not run from an install") && words.contains("button: Close"), "{words}");
        assert_eq!(mac_words_in(&words, &[room.home.as_path()]), Vec::<&str>::new(), "{words}");
        let boxes = drawn(cx, room.handle);
        assert!(boxes.has("leave-close") && !boxes.has("leave-finish"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
        assert!(room.record.of("recycle").is_empty() && room.record.of("uninstaller").is_empty() && room.record.of("show").is_empty());
    });
}

#[gpui_kit::test]
fn when_the_uninstaller_cannot_be_started_the_sheet_says_why_quits_nothing_and_offers_the_file_in_explorer(cx: &mut TestAppContext) {
    as_a_pc(|| {
        if the_environment_says_where_scripts_are() {
            return;
        }
        let room = the_room(cx, Page::About, "leave-pc-setup-fails", &[], |stand| {
            stand.install = Leaving::Setup(stand.home.join("Programs").join("Cursio").join("unins000.exe"));
            stand.start_fails = Some("it is in use");
        });
        let uninstaller = room.home.join("Programs").join("Cursio").join("unins000.exe");
        let quits = count_quit_and_end(cx, &room.view);
        open_sheet(cx, &room, Page::About, "leave-mac-open");
        press_button(cx, &room, "leave-go");
        press_button(cx, &room, "leave-finish");
        let seen = said_of(cx, &room);
        assert!(seen.contains("start failed: it is in use"), "{seen}");
        assert!(seen.contains(&format!("last: show {} in Explorer", uninstaller.display())), "the file is shown where it could not be started: {seen}");
        let words = over_the_button(&seen);
        assert!(words.contains("button: Show in Explorer") && words.contains("take it away from there yourself"), "{words}");
        assert_eq!(*quits.borrow(), 0, "the window does not quit with the program still there");
        press_button(cx, &room, "leave-finish");
        assert_eq!(room.record.of("show"), [uninstaller.display().to_string()]);
        assert_eq!(room.record.of("uninstaller").len(), 1, "the start is not tried a second time by the button that now shows the file");
        assert_eq!(*quits.borrow(), 0);
    });
}

#[gpui_kit::test]
fn when_the_helper_that_moves_the_folder_cannot_be_started_the_sheet_says_why_and_the_folder_stays(cx: &mut TestAppContext) {
    as_a_pc(|| {
        if the_environment_says_where_scripts_are() {
            return;
        }
        let room = the_room(cx, Page::About, "leave-pc-zip-fails", &[], |stand| {
            stand.install = Leaving::Folder(stand.home.join("Programs").join("Cursio"));
            stand.start_fails = Some("it is not there");
        });
        let folder = room.home.join("Programs").join("Cursio");
        let quits = count_quit_and_end(cx, &room.view);
        open_sheet(cx, &room, Page::About, "leave-mac-open");
        press_button(cx, &room, "leave-go");
        press_button(cx, &room, "leave-finish");
        let seen = said_of(cx, &room);
        assert!(seen.contains("start failed: it is not there"), "{seen}");
        assert!(seen.contains(&format!("last: show {} in Explorer", folder.display())), "{seen}");
        assert_eq!(*quits.borrow(), 0);
        press_button(cx, &room, "leave-finish");
        assert_eq!(room.record.of("recycle").len(), 1, "the helper is started once");
        assert_eq!(room.record.of("show"), [folder.display().to_string()]);
    });
}

// ---- what stays ------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_sheet_of_a_pc_says_where_the_data_stays_and_a_button_shows_that_folder_in_explorer(cx: &mut TestAppContext) {
    as_a_pc(|| {
        if the_environment_says_where_scripts_are() {
            return;
        }
        let room = pressed_to_the_end(cx, "leave-pc-data", |stand| stand.install = Leaving::Folder(stand.home.join("Programs").join("Cursio")));
        let data = room.home.join("data");
        let seen = said_of(cx, &room);
        assert!(seen.contains(&format!("data: {}", data.display())), "the dump has the folder that stays: {seen}");
        assert!(seen.contains("stays: ") && !seen.contains("stays: 0 places"), "{seen}");
        let boxes = drawn(cx, room.handle);
        assert!(boxes.has("leave-show-data"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
        let quits = count_quit_and_end(cx, &room.view);
        press_button(cx, &room, "leave-show-data");
        assert_eq!(room.record.of("show"), [data.display().to_string()], "the folder of the data is shown, and no other");
        assert!(room.record.of("recycle").is_empty() && room.record.of("uninstaller").is_empty(), "showing it takes nothing away");
        assert_eq!(*quits.borrow(), 0);
        assert!(said_of(cx, &room).contains("leave sheet: mac, done"), "the sheet stays");
    });
}

#[gpui_kit::test]
fn the_sheet_of_a_mac_has_no_button_for_a_data_folder_and_keeps_the_words_of_the_trash(cx: &mut TestAppContext) {
    if the_environment_says_where_scripts_are() {
        return;
    }
    let room = the_room(cx, Page::About, "leave-pc-mac-sheet", &[], |_| {});
    open_sheet(cx, &room, Page::About, "leave-mac-open");
    let asking = the_sheet_in(&said_of(cx, &room));
    assert!(asking.contains("lead: This takes Cursio out of your agents and off this Mac"), "{asking}");
    press_button(cx, &room, "leave-go");
    let seen = said_of(cx, &room);
    let words = over_the_button(&seen);
    assert!(words.contains("Trash") && !words.contains("Recycle Bin") && !words.contains("Explorer"), "the Mac's sheet is the Mac's: {words}");
    assert!(!the_sheet_in(&seen).contains("data: "), "the Mac's sheet says no more of the data folder than it did: {seen}");
    assert!(!drawn(cx, room.handle).has("leave-show-data"));
}

// ---- a window that keeps its data apart ---------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_window_that_keeps_its_data_apart_refuses_the_sheet_of_a_pc_in_the_words_of_a_pc_and_changes_nothing(cx: &mut TestAppContext) {
    as_a_pc(|| {
        let room = the_room(cx, Page::About, "leave-pc-trial", &[], |_| {});
        let data = home_of("leave-pc-trial-data");
        cx.update(|cx| {
            let trial = Places::trial_under(&data, &room.home);
            room.view.update(cx, |view, _| view.setup.places = Some(trial));
        });
        let before = tree(&room.home);
        open_sheet(cx, &room, Page::About, "leave-mac-open");
        let seen = said_of(cx, &room);
        assert!(seen.contains("leave sheet: mac, refused"), "{seen}");
        assert!(seen.contains("lead: This window keeps its data in a folder of its own") && seen.contains("this PC as they are"), "{seen}");
        assert_eq!(mac_words_in(&the_sheet_in(&seen), &[room.home.as_path()]), Vec::<&str>::new(), "{seen}");
        let boxes = drawn(cx, room.handle);
        assert!(boxes.has("leave-close") && !boxes.has("leave-go"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
        press_button(cx, &room, "leave-close");
        assert_eq!(tree(&room.home), before, "nothing was taken out");
        assert!(room.record.lines().is_empty(), "nothing was asked of the machine: {:?}", room.record.lines());
    });
}
