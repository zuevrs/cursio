//! The sheet `Move settings` (`transfer_sheet.rs`) where two rows of a file meet over one key and the warning comes and goes with the row that holds the key, where Cancel and Undo are pressed, where the
//! keyboard is when the button that had it goes with its own press, and where what the system's panel answers comes late. Every window works on a settings file and a folder of the way back that are the
//! test's own (`Transfer::in_files`), and every key and file here is made up: no test reads or writes what is the person's.

use super::keyboard_page::{hit, plus};
use super::rows_keyboard::{keyboard_is, tap};
use super::transfer_flows::{Room, choose, file_from, folder, hit_key, open_export, press, sheet_says, the_room, untick};
use super::*;
use crate::settings_transfer::Platform;
use crate::settings_transfer::apply;

/// This computer has Next tab on Option-J.
const HERE: &str = "[keys]\nnext-tab = [\"alt-j\"]\n";
/// What another Mac has: Next tab moved to Option-K, and Option-J given to Find next.
const THERE: &str = "[keys]\nnext-tab = [\"alt-k\"]\nfind-next = [\"alt-j\"]\n";
/// What another Mac has when it gives Option-J to Find next and leaves Next tab alone.
const THERE_ALONE: &str = "[keys]\nfind-next = [\"alt-j\"]\n";
/// A computer with one look of its own and Next tab and Split right on keys of their own.
const FIRST: &str = "density = \"compact\"\n[keys]\nnext-tab = [\"alt-j\"]\nsplit-right = [\"alt-m\"]\n";
/// What another Mac has of those: a look, Next tab moved and Find next given a key.
const SECOND: &str = "density = \"comfortable\"\n[keys]\nnext-tab = [\"alt-k\"]\nfind-next = [\"alt-l\"]\n";
/// A computer that has two parts to save: a look and a shortcut.
const TWO_PARTS: &str = "density = \"compact\"\n[keys]\nnext-tab = [\"alt-j\"]\n";
/// What another Mac has when it moves New tab to Option-K.
const MOVES_NEW_TAB: &str = "[keys]\nnew-tab = [\"alt-k\"]\n";

/// The tick of a row of the preview put to `on`, as a press on it does.
fn tick(cx: &mut TestAppContext, room: &Room, id: &str, on: bool) {
    cx.update_window(room.handle, |_, _, cx| room.view.update(cx, |view, cx| view.transfer_tick(id, on, cx))).expect("the window is open");
    cx.run_until_parked();
    drawn(cx, room.handle);
}

/// Whether the box of a row of the preview stands wholly inside what the sheet scrolls.
fn in_sight(cx: &mut TestAppContext, room: &Room, id: &str) -> bool {
    let boxes = drawn(cx, room.handle);
    let (row, scroll) = (boxes.at(&format!("transfer-row-{id}")), boxes.at("transfer-scroll"));
    row.y >= scroll.y - 1.0 && row.bottom() <= scroll.bottom() + 1.0
}

/// The name of the last row that the preview says, which is the last tick that Tab comes to before the buttons.
fn last_row(says: &str) -> String {
    says.lines().filter_map(|line| line.trim().strip_prefix("row ")).filter_map(|rest| rest.split(':').next()).last().expect("the preview has a row").to_string()
}

/// The window is taken to a page, and the page is given the keyboard, as `keyboard_page::open` does for the Keyboard page.
fn on_page(cx: &mut TestAppContext, room: &Room, page: Page) {
    cx.update_window(room.handle, |_, window, cx| {
        room.view.update(cx, |view, cx| {
            view.go(page, window, cx);
            window.focus(&view.focus, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, room.handle);
}

/// The keyboard is put on the stop called `name`, as a Tab that came to it would, and the window draws.
fn keyboard_to(cx: &mut TestAppContext, room: &Room, name: &str) {
    cx.update_window(room.handle, |_, window, cx| {
        room.view.update(cx, |view, cx| {
            let stop = view.stop(name, cx);
            window.focus(&stop, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, room.handle);
}

#[gpui_kit::test]
fn a_key_that_another_row_gives_up_is_no_clash_and_its_warning_comes_and_goes_with_that_row(cx: &mut TestAppContext) {
    let room = the_room(cx, Some(HERE));
    let incoming = file_from(&room, "there.toml", THERE, Platform::Mac);
    choose(cx, &room, &incoming);
    let says = sheet_says(cx, &room);
    assert!(says.contains("row next-tab: ticked;") && says.contains("row find-next: ticked;"), "the file gives Option-J up and takes it in one go, which is no clash: {says}");
    assert!(!says.contains("meets:"), "{says}");

    // Next tab is left where it is: Option-J is its again, so the row that wanted the key is left unticked, with the reason.
    untick(cx, &room, "next-tab");
    let says = sheet_says(cx, &room);
    assert!(says.contains("row find-next: unticked;") && says.contains("meets: Next tab"), "{says}");
    assert!(says.contains("sets: 0"), "{says}");
    assert!(in_sight(cx, &room, "find-next"), "the row with the warning is in sight");
    // With nothing ticked Apply does nothing and the sheet stays where it was.
    press(cx, &room, "transfer-apply");
    assert!(sheet_says(cx, &room).contains("transfer sheet: preview"));
    assert_eq!(room.place.text().as_deref(), Some(HERE), "nothing was written");

    // Next tab is ticked again: the warning is gone, and the row that had it is still there and in sight, unticked, for the person to tick.
    tick(cx, &room, "next-tab", true);
    let says = sheet_says(cx, &room);
    assert!(!says.contains("meets:"), "the warning goes with the clash: {says}");
    assert!(says.contains("row find-next: unticked;") && says.contains("sets: 1"), "the row is the person's to tick: {says}");
    assert!(in_sight(cx, &room, "find-next"), "the row stays in sight when its warning goes");

    // Apply writes what is ticked and not the row that was left, and Undo puts that back.
    press(cx, &room, "transfer-apply");
    let after = room.place.text().expect("the file");
    assert!(after.contains("next-tab = [\"alt-k\"]") && !after.contains("find-next"), "the row that was left is not written: {after}");
    press(cx, &room, "transfer-undo");
    assert!(sheet_says(cx, &room).contains("transfer sheet: undone"));
    let back = room.place.text().expect("the file");
    assert!(back.contains("next-tab = [\"alt-j\"]") && !back.contains("alt-k") && !back.contains("find-next"), "everything is as it was: {back}");
}

#[gpui_kit::test]
fn a_row_that_meets_a_key_stays_unticked_when_it_is_pressed_and_a_cancelled_preview_leaves_the_file_and_the_way_back_alone(cx: &mut TestAppContext) {
    let room = the_room(cx, Some(HERE));
    let incoming = file_from(&room, "alone.toml", THERE_ALONE, Platform::Mac);
    choose(cx, &room, &incoming);
    let says = sheet_says(cx, &room);
    assert!(says.contains("row find-next: unticked;") && says.contains("meets: Next tab") && says.contains("sets: 0"), "{says}");

    press(cx, &room, "transfer-tick-find-next");
    let says = sheet_says(cx, &room);
    assert!(says.contains("row find-next: unticked;") && says.contains("meets: Next tab"), "a press on the tick of a row that meets a key gives it none: {says}");

    press(cx, &room, "transfer-cancel");
    assert!(!sheet_says(cx, &room).contains("transfer sheet"), "Cancel puts the sheet away");
    assert_eq!(room.place.text().as_deref(), Some(HERE), "nothing was written");
    assert!(!apply::has_undo(&room.place.data), "a preview that was cancelled has made nothing to take back");

    // The same file again is a preview made anew, as it was the first time.
    choose(cx, &room, &incoming);
    let says = sheet_says(cx, &room);
    assert!(says.contains("row find-next: unticked;") && says.contains("meets: Next tab"), "{says}");
}

#[gpui_kit::test]
fn a_cancelled_preview_leaves_the_way_back_of_the_transfer_before_it_and_the_sheet_never_offers_it_again(cx: &mut TestAppContext) {
    let room = the_room(cx, Some(FIRST));
    let incoming = file_from(&room, "second.toml", SECOND, Platform::Mac);
    choose(cx, &room, &incoming);
    press(cx, &room, "transfer-apply");
    assert!(sheet_says(cx, &room).contains("transfer sheet: applied"));
    press(cx, &room, "transfer-close");
    assert!(apply::has_undo(&room.place.data), "the transfer left how to take it back");
    let written = room.place.text();

    // Another preview of the file that is no longer different says so, and cancelling it touches nothing: the way back stays for the file that it is for.
    choose(cx, &room, &incoming);
    let says = sheet_says(cx, &room);
    assert!(says.contains("transfer sheet: preview") && says.contains("sets: 0"), "{says}");
    assert!(!drawn(cx, room.handle).has("transfer-undo"), "a preview does not offer the Undo of the transfer before it: {says}");
    press(cx, &room, "transfer-cancel");
    assert_eq!(room.place.text(), written, "Cancel wrote nothing");
    assert!(apply::has_undo(&room.place.data), "Cancel left the way back where it was");
}

#[gpui_kit::test]
fn undo_puts_back_the_keys_a_transfer_gave_and_leaves_the_key_that_was_changed_by_hand_since(cx: &mut TestAppContext) {
    let room = the_room(cx, Some(FIRST));
    let incoming = file_from(&room, "second.toml", SECOND, Platform::Mac);
    choose(cx, &room, &incoming);
    let says = sheet_says(cx, &room);
    for row in ["density", "next-tab", "find-next"] {
        assert!(says.contains(&format!("row {row}: ticked;")), "{row}: {says}");
    }
    press(cx, &room, "transfer-apply");
    let after = room.place.text().expect("the file");
    assert!(after.contains("next-tab = [\"alt-k\"]") && after.contains("find-next = [\"alt-l\"]") && after.contains("density = \"comfortable\""), "{after}");

    // The person puts Next tab on another key by hand before taking the transfer back.
    room.place.edit(|text| text.replace("alt-k", "alt-q"));
    press(cx, &room, "transfer-undo");
    let says = sheet_says(cx, &room);
    assert!(says.contains("transfer sheet: undone") && says.contains("put back: 2; left as changed since: 1"), "{says}");
    let back = room.place.text().expect("the file");
    assert!(back.contains("next-tab = [\"alt-q\"]"), "the key that was changed by hand is the person's: {back}");
    assert!(!back.contains("find-next"), "the shortcut that came with the transfer is gone: {back}");
    assert!(back.contains("density = \"compact\"") && back.contains("split-right = [\"alt-m\"]"), "the look is back and the shortcut the transfer never touched stands: {back}");
}

#[gpui_kit::test]
fn a_tick_flipped_with_the_keyboard_keeps_the_keyboard_while_the_warnings_of_the_rows_come_and_go(cx: &mut TestAppContext) {
    let room = the_room(cx, Some(HERE));
    let incoming = file_from(&room, "there.toml", THERE, Platform::Mac);
    choose(cx, &room, &incoming);
    keyboard_to(cx, &room, "transfer-tick-next-tab");

    tap(cx, room.handle, "space");
    let says = sheet_says(cx, &room);
    assert!(says.contains("row next-tab: unticked;") && says.contains("meets: Next tab"), "Space flips the tick, and the row that wanted the key says what is in its way: {says}");
    assert_eq!(keyboard_is(cx, &room.view).0, "transfer-tick-next-tab", "the keyboard stays on the tick that was flipped: {says}");

    tap(cx, room.handle, "space");
    let says = sheet_says(cx, &room);
    assert!(says.contains("row next-tab: ticked;") && !says.contains("meets:"), "{says}");
    assert_eq!(keyboard_is(cx, &room.view).0, "transfer-tick-next-tab", "and it stays when the warning goes: {says}");
}

#[gpui_kit::test]
fn the_keyboard_stays_in_the_sheet_when_apply_and_undo_take_their_own_button_away(cx: &mut TestAppContext) {
    let room = the_room(cx, Some(HERE));
    let incoming = file_from(&room, "there.toml", THERE, Platform::Mac);
    choose(cx, &room, &incoming);
    // The last tick, and then Tab goes to Cancel and to Apply, which are buttons of the kit and no stops of the page's own.
    let last = last_row(&sheet_says(cx, &room));
    // Reach the last switch by the same Tab sequence as the window. Forcing focus skips the traversal into the sheet.
    assert!(super::rows_keyboard::tab_to(cx, room.handle, &room.view, &format!("transfer-tick-{last}"), 4), "Tab reaches the last offered key");
    tap(cx, room.handle, "tab");
    tap(cx, room.handle, "tab");
    tap(cx, room.handle, "enter");
    let says = sheet_says(cx, &room);
    assert!(says.contains("transfer sheet: applied"), "Enter pressed Apply: {says}");

    // Apply went with its press. The keys of the sheet still reach it: Tab comes to Undo, and Enter takes the transfer back.
    tap(cx, room.handle, "tab");
    tap(cx, room.handle, "enter");
    let says = sheet_says(cx, &room);
    assert!(says.contains("transfer sheet: undone"), "the keyboard was not left on what is not drawn: {says}");
    let back = room.place.text().expect("the file");
    assert!(back.contains("next-tab = [\"alt-j\"]") && !back.contains("alt-k") && !back.contains("find-next"), "Undo put everything back: {back}");

    // And Escape puts the sheet away, which only a keyboard that is inside the sheet can ask for.
    hit_key(cx, &room, "escape");
    assert!(!sheet_says(cx, &room).contains("transfer sheet"), "Escape is heard");
    assert_eq!(keyboard_is(cx, &room.view).0, "settings", "the keyboard goes back to the page");
}

#[gpui_kit::test]
fn a_place_that_the_panel_answers_after_the_sheet_was_put_away_writes_nothing(cx: &mut TestAppContext) {
    let room = the_room(cx, Some(TWO_PARTS));
    open_export(cx, &room);
    press(cx, &room, "transfer-save");
    assert!(cx.did_prompt_for_new_path(), "Save asked the system for a place");
    press(cx, &room, "transfer-cancel");
    assert!(!sheet_says(cx, &room).contains("transfer sheet"));

    let out = folder(&room).join("late.toml");
    let answer = out.clone();
    cx.simulate_new_path_selection(move |_| Some(answer));
    cx.run_until_parked();
    drawn(cx, room.handle);
    assert!(!out.exists(), "the sheet that asked is gone, so no file is made");
    assert!(!sheet_says(cx, &room).contains("transfer sheet"), "and no sheet comes back for it");
}

#[gpui_kit::test]
fn a_place_that_the_panel_answers_for_a_sheet_that_is_gone_is_not_for_the_sheet_opened_after_it(cx: &mut TestAppContext) {
    let room = the_room(cx, Some(TWO_PARTS));
    open_export(cx, &room);
    // The person of the first sheet leaves the shortcuts out, asks for a place, and puts the sheet away while the panel is still up.
    press(cx, &room, "transfer-part-keys");
    press(cx, &room, "transfer-save");
    assert!(cx.did_prompt_for_new_path(), "Save asked the system for a place");
    press(cx, &room, "transfer-cancel");
    // A second sheet, with everything ticked, is opened.
    press(cx, &room, "transfer-export");
    let says = sheet_says(cx, &room);
    assert!(says.contains("transfer sheet: export") && says.contains("part keys: ticked;"), "{says}");

    let out = folder(&room).join("late.toml");
    let answer = out.clone();
    cx.simulate_new_path_selection(move |_| Some(answer));
    cx.run_until_parked();
    drawn(cx, room.handle);
    let says = sheet_says(cx, &room);
    assert!(!out.exists(), "an answer to the panel of the first sheet makes no file out of the second: {says}");
    assert!(says.contains("transfer sheet: export"), "the second sheet is as it was: {says}");
}

#[gpui_kit::test]
fn a_file_that_the_panel_answers_while_another_sheet_is_open_changes_nothing(cx: &mut TestAppContext) {
    let room = the_room(cx, Some(HERE));
    let incoming = file_from(&room, "there.toml", THERE, Platform::Mac);
    open_more(cx, room.handle, &room.view, general_page::MORE_ID);
    press(cx, &room, "transfer-import");
    assert!(cx.did_prompt_for_paths(), "Import asked the system for a file");
    press(cx, &room, "transfer-export");
    assert!(sheet_says(cx, &room).contains("transfer sheet: export"));

    cx.simulate_path_prompt_response(move |_| Some(vec![incoming]));
    cx.run_until_parked();
    drawn(cx, room.handle);
    let says = sheet_says(cx, &room);
    assert!(says.contains("transfer sheet: export") && !says.contains("transfer sheet: preview"), "the sheet that is open is not taken over by a file: {says}");
    assert_eq!(room.place.text().as_deref(), Some(HERE));
}

#[gpui_kit::test]
fn the_undo_of_a_key_put_on_the_keyboard_page_is_gone_once_a_transfer_has_moved_the_keys(cx: &mut TestAppContext) {
    let room = the_room(cx, Some(HERE));
    cx.update(crate::app::bind_keys);

    // A key is put on New tab by hand, and the row says so with an Undo.
    on_page(cx, &room, Page::Shortcuts);
    plus(cx, room.handle, &room.view, "new-tab");
    hit(cx, room.handle, "alt-cmd-j");
    assert!(drawn(cx, room.handle).has("key-undo-new-tab"), "the row has its Undo: {}", sheet_says(cx, &room));

    // A transfer then moves New tab to another key.
    on_page(cx, &room, Page::General);
    let incoming = file_from(&room, "there.toml", MOVES_NEW_TAB, Platform::Mac);
    open_more(cx, room.handle, &room.view, general_page::MORE_ID);
    choose(cx, &room, &incoming);
    press(cx, &room, "transfer-apply");
    let after = room.place.text().expect("the file");
    assert!(after.contains("new-tab = [\"alt-k\"]"), "the transfer moved New tab: {after}");
    press(cx, &room, "transfer-close");

    // The Undo of the row would write the keys that New tab had before the key put by hand, over the transfer. The row has none any more.
    on_page(cx, &room, Page::Shortcuts);
    assert!(!drawn(cx, room.handle).has("key-undo-new-tab"), "an Undo that would write over what the transfer gave is not offered: {}", sheet_says(cx, &room));
    assert!(!sheet_says(cx, &room).contains("undo of new-tab"), "{}", sheet_says(cx, &room));
}
