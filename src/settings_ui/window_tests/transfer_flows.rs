//! The sheet that moves settings between computers (`transfer_sheet.rs`), in GPUI's test platform: the two buttons behind General's More, what Export lists and writes, what Import lists from a file that
//! the other kind of computer made, what Apply writes and Undo puts back, a file that changed after the preview, and files that are no settings file. Every window works on a settings file and a folder
//! for the way back in a folder of the test's own (`Transfer::in_files`): no test reads or writes the settings of whoever runs it, and every path and command in these files is inert.

use super::*;
use crate::settings_transfer::Platform;
use crate::settings_transfer::allow::Section;
use crate::settings_transfer::file;
use crate::settings_transfer::fixtures_tests::{self as fixtures, Place, SENTINEL};
use crate::testkit::pc_keys::as_a_pc;
use std::path::{Path, PathBuf};

/// A window on General with a settings file of its own for the sheet, holding `own` (none: the person has no file yet).
pub(super) struct Room {
    _guard: WindowGuard,
    pub(super) handle: AnyWindowHandle,
    pub(super) view: Entity<SettingsView>,
    pub(super) place: Place,
}

pub(super) fn the_room(cx: &mut TestAppContext, own: Option<&str>) -> Room {
    let place = Place::new(own);
    let (guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    let (settings, way_back) = (place.config.clone(), place.data.clone());
    cx.update(|cx| view.update(cx, |view, _| view.transfer.in_files(settings, way_back)));
    Room { _guard: guard, handle, view, place }
}

/// A press on a control of the window, and what it does run to its end.
pub(super) fn press(cx: &mut TestAppContext, room: &Room, name: &str) {
    click(cx, room.handle, name);
    cx.run_until_parked();
    drawn(cx, room.handle);
}

pub(super) fn hit_key(cx: &mut TestAppContext, room: &Room, name: &'static str) {
    cx.update_window(room.handle, move |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse(name).expect("a key"), cx)).expect("the window is open");
    cx.run_until_parked();
    drawn(cx, room.handle);
}

/// The fold More of General opened and the sheet's export side opened by its button, as a hand does.
pub(super) fn open_export(cx: &mut TestAppContext, room: &Room) {
    open_more(cx, room.handle, &room.view, general_page::MORE_ID);
    press(cx, room, "transfer-export");
}

/// The file that the panel for a file would answer: what the sheet does with it is what a script's `answer_paths` does.
pub(super) fn choose(cx: &mut TestAppContext, room: &Room, path: &Path) {
    let path = path.to_path_buf();
    cx.update_window(room.handle, |_, window, cx| room.view.update(cx, |view, cx| view.transfer_file_chosen(&path, window, cx))).expect("the window is open");
    cx.run_until_parked();
    drawn(cx, room.handle);
}

/// The place that the panel for a new file would answer: what the sheet does with it is what a script's `answer_save` does.
fn save_to(cx: &mut TestAppContext, room: &Room, path: &Path) {
    let path = path.to_path_buf();
    cx.update_window(room.handle, |_, _, cx| room.view.update(cx, |view, cx| view.transfer_saved_to(&path, cx))).expect("the window is open");
    cx.run_until_parked();
    drawn(cx, room.handle);
}

/// The folder of the test's own where the settings file stands, and where the files that come from "another computer" are made.
pub(super) fn folder(room: &Room) -> PathBuf {
    room.place.config.parent().expect("a folder").to_path_buf()
}

/// A settings file as `from` made it out of `config`, written in the folder of the test.
pub(super) fn file_from(room: &Room, name: &str, config: &str, from: Platform) -> PathBuf {
    let made = file::export(Some(config), from, &Section::ALL).expect("a file is made");
    let path = folder(room).join(name);
    std::fs::write(&path, made.text).expect("the file is written");
    path
}

/// The tick of a row of the preview, by the name of its setting, as a press on it does.
pub(super) fn untick(cx: &mut TestAppContext, room: &Room, id: &str) {
    cx.update_window(room.handle, |_, _, cx| room.view.update(cx, |view, cx| view.transfer_tick(id, false, cx))).expect("the window is open");
    cx.run_until_parked();
    drawn(cx, room.handle);
}

/// The settings of a person on a Mac, with a look of the person's own made one of the named looks: what a preview shows of this computer's own settings is the person's to read, and a test that
/// looks for what must never be said finds nothing in it.
fn mac_settings() -> String {
    fixtures::MAC.replace("my-own-look-SENTINEL", "nord")
}

pub(super) fn sheet_says(cx: &mut TestAppContext, room: &Room) -> String {
    said(cx, &room.view)
}

#[gpui_kit::test]
fn the_buttons_stand_behind_more_on_general_and_a_search_finds_the_row(cx: &mut TestAppContext) {
    let room = the_room(cx, None);
    let rows = cx.update(|cx| room.view.read(cx).searchable_of(Page::General));
    let row = rows.iter().find(|row| row.0 == tr!(transfer_sheet::TITLE)).expect("General lists the row for a search");
    assert_eq!(row.3, Some(general_page::MORE_ID), "the row is behind More, with the rows a person sets once");
    for typed in ["export settings", "import settings", "mac windows"] {
        let hits = super::agent_list::found(cx, room.handle, &room.view, typed);
        assert!(hits.iter().any(|hit| *hit == format!("general/{}", tr!(transfer_sheet::TITLE))), "{typed:?} finds the row: {hits:?}");
    }
    cx.update_window(room.handle, |_, window, cx| room.view.update(cx, |view, cx| view.search.update(cx, |field, cx| field.clear(window, cx)))).expect("the window is open");
    let boxes = drawn(cx, room.handle);
    assert!(!boxes.has("transfer-export") && !boxes.has("transfer-import"), "with More shut the page at rest has neither button");
    open_more(cx, room.handle, &room.view, general_page::MORE_ID);
    let boxes = drawn(cx, room.handle);
    assert!(boxes.has("transfer-export") && boxes.has("transfer-import"), "More has both: {:?}", boxes.0.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn export_lists_the_parts_writes_only_those_ticked_and_leaves_the_settings_file_alone(cx: &mut TestAppContext) {
    let room = the_room(cx, Some(fixtures::MAC));
    open_export(cx, &room);
    let says = sheet_says(cx, &room);
    assert!(says.contains("transfer sheet: export"), "{says}");
    for part in ["appearance", "terminal", "keys"] {
        assert!(says.contains(&format!("part {part}: ticked;")), "{part} is offered, ticked: {says}");
    }
    // The person leaves the shortcuts out, and says where the file goes.
    press(cx, &room, "transfer-part-keys");
    assert!(sheet_says(cx, &room).contains("part keys: unticked;"));
    let out = folder(&room).join("mine.toml");
    save_to(cx, &room, &out);
    let says = sheet_says(cx, &room);
    assert!(says.contains("transfer sheet: exported") && says.contains("saved: mine.toml;"), "{says}");
    let text = std::fs::read_to_string(&out).expect("the file is there");
    let doc = file::read(&text).expect("what was written reads again");
    assert_eq!(doc.from, Platform::Mac);
    assert!(!doc.values.is_empty(), "the settings that were ticked are in it");
    assert!(doc.keys.is_empty(), "the shortcuts that were not ticked are not: {text}");
    assert!(!text.contains(SENTINEL), "nothing of what never travels got into the file: {text}");
    assert_eq!(room.place.text().as_deref(), Some(fixtures::MAC), "the settings file of the person was not touched");
}

#[gpui_kit::test]
fn the_settings_file_itself_is_never_the_place_to_save_to(cx: &mut TestAppContext) {
    let room = the_room(cx, Some(fixtures::MAC));
    open_export(cx, &room);
    save_to(cx, &room, &room.place.config.clone());
    let says = sheet_says(cx, &room);
    assert!(says.contains("transfer sheet: failed") && says.contains("problem: That is this computer's own settings file"), "{says}");
    assert_eq!(room.place.text().as_deref(), Some(fixtures::MAC), "nothing was written over it");
}

#[gpui_kit::test]
fn a_computer_with_nothing_changed_has_nothing_to_save_and_says_so(cx: &mut TestAppContext) {
    let room = the_room(cx, None);
    open_export(cx, &room);
    let says = sheet_says(cx, &room);
    assert!(says.contains("transfer sheet: failed") && says.contains("problem: None of the settings that can be moved is changed here"), "{says}");
    press(cx, &room, "transfer-close");
    assert!(!sheet_says(cx, &room).contains("transfer sheet"), "Close puts the sheet away");
}

#[gpui_kit::test]
fn a_file_from_windows_is_listed_and_nothing_is_written_until_apply_and_undo_puts_it_back(cx: &mut TestAppContext) {
    let mac = mac_settings();
    let room = the_room(cx, Some(&mac));
    let incoming = file_from(&room, "windows.toml", fixtures::WINDOWS, Platform::Windows);
    choose(cx, &room, &incoming);
    let says = sheet_says(cx, &room);
    assert!(says.contains("transfer sheet: preview") && says.contains("file: windows.toml; from windows; here mac"), "{says}");
    assert!(says.contains("row density: ticked;"), "a setting that differs and moves nothing is ticked: {says}");
    assert!(says.contains("row next-tab: unticked;"), "a key that is pressed with another key here is left to the person: {says}");
    assert!(says.contains("note: Control on Windows is Command here"), "{says}");
    assert!(!says.contains(SENTINEL), "nothing the files hold that never travels is said: {says}");
    assert_eq!(room.place.text().as_deref(), Some(mac.as_str()), "the preview writes nothing");

    press(cx, &room, "transfer-apply");
    let says = sheet_says(cx, &room);
    assert!(says.contains("transfer sheet: applied") && says.contains("copy kept: true"), "{says}");
    let after = room.place.text().expect("the file");
    assert!(after.contains("density = \"comfortable\""), "{after}");
    assert!(after.starts_with("# my settings"), "the person's comment is still the first line: {after}");
    assert!(after.contains("api_key = \"SENTINEL-key-0000\"") && after.contains("[[agents]]"), "what is only this computer's is as it was: {after}");
    assert!(after.contains("next-tab = [\"cmd-shift-y\"]"), "the key that was not ticked is as it was: {after}");
    assert!(after.contains("find-next = [\"alt-l\"]"), "a key with no Control in it came across at once: {after}");

    press(cx, &room, "transfer-undo");
    let says = sheet_says(cx, &room);
    assert!(says.contains("transfer sheet: undone") && says.contains("left as changed since: 0"), "{says}");
    let back = room.place.text().expect("the file");
    assert!(back.contains("density = \"compact\"") && back.contains("theme_dark = \"nord\""), "{back}");
}

#[gpui_kit::test]
fn a_ticked_row_that_is_unticked_is_not_written(cx: &mut TestAppContext) {
    let room = the_room(cx, Some(&mac_settings()));
    let incoming = file_from(&room, "windows.toml", fixtures::WINDOWS, Platform::Windows);
    choose(cx, &room, &incoming);
    untick(cx, &room, "density");
    assert!(sheet_says(cx, &room).contains("row density: unticked;"));
    press(cx, &room, "transfer-apply");
    let after = room.place.text().expect("the file");
    assert!(after.contains("density = \"compact\""), "the row that was unticked is as it was: {after}");
    assert!(after.contains("ui_scale = 100"), "a row that stayed ticked was written: {after}");
}

#[gpui_kit::test]
fn a_change_of_the_file_after_the_preview_stops_apply_and_writes_nothing(cx: &mut TestAppContext) {
    let room = the_room(cx, Some(fixtures::MAC));
    let incoming = file_from(&room, "windows.toml", fixtures::WINDOWS, Platform::Windows);
    choose(cx, &room, &incoming);
    room.place.edit(|text| format!("{text}\n# edited by hand\n"));
    let edited = room.place.text();
    press(cx, &room, "transfer-apply");
    let says = sheet_says(cx, &room);
    assert!(says.contains("transfer sheet: failed") && says.contains("problem: Your settings changed while this was open"), "{says}");
    assert_eq!(room.place.text(), edited, "the file is as the hand left it, and no copy of it was made");
}

/// The two files that the focused script of the window (`transfer_move`) hands the sheet, read the way it reads them: what its checks look for is what these say.
#[gpui_kit::test]
fn a_clean_file_of_a_pc_and_one_written_by_hand_are_listed_and_the_hand_written_one_says_nothing_it_holds(cx: &mut TestAppContext) {
    let mac = mac_settings();
    let room = the_room(cx, Some(&mac));
    let clean = folder(&room).join("windows.toml");
    std::fs::write(&clean, fixtures::WINDOWS_EXPORT).unwrap();
    choose(cx, &room, &clean);
    let says = sheet_says(cx, &room);
    assert!(says.contains("file: windows.toml; from windows; here mac"), "{says}");
    for ticked in ["density", "ui_scale", "font_size", "cursor_shape"] {
        assert!(says.contains(&format!("row {ticked}: ticked;")), "{ticked}: {says}");
    }
    for left_to_the_person in ["next-tab", "split-right"] {
        assert!(says.contains(&format!("row {left_to_the_person}: unticked;")), "{left_to_the_person}: {says}");
    }
    press(cx, &room, "transfer-cancel");

    let by_hand = folder(&room).join("by_hand.toml");
    std::fs::write(&by_hand, fixtures::BY_HAND).unwrap();
    choose(cx, &room, &by_hand);
    let says = sheet_says(cx, &room);
    assert!(says.contains("file: by_hand.toml; from windows; here mac"), "{says}");
    assert!(says.contains("row density: ticked;"), "{says}");
    for name in ["Dark theme", "Interface size", "Font", "shell", "quit", "new-tab", "computers", "agents"] {
        assert!(says.contains(&format!("not taken: {name}")), "{name} is said to be left: {says}");
    }
    for never in [SENTINEL, "C:\\", "Windows\\System32", "example"] {
        assert!(!says.contains(never), "{never:?} is not said: {says}");
    }
    press(cx, &room, "transfer-apply");
    let after = room.place.text().expect("the file");
    assert!(after.contains("density = \"comfortable\""), "{after}");
    assert!(!after.contains("C:\\") && !after.contains("System32"), "nothing that was in the way came across: {after}");
    // This computer has a computer of its own in its file (`[computers.laptop]`), so the words of the table are in the file after, and what is asked is that the file wrote none besides it and left it as
    // it was: the table that the hand-written file has under that name (it says no user) did not replace it.
    assert_eq!(after.matches("[computers").count(), mac.matches("[computers").count(), "no computer came across: {after}");
    assert!(after.contains("[computers.laptop]\nhost = \"SENTINEL-host.example\"\nuser = \"SENTINEL-user\"\n"), "this computer's own computer is as it was: {after}");
    assert_eq!(after.matches("[[agents]]").count(), 1, "this computer's own agents are as they were: {after}");
}

#[gpui_kit::test]
fn on_a_pc_a_file_from_a_mac_has_its_command_keys_come_over_as_control_and_not_ticked(cx: &mut TestAppContext) {
    as_a_pc(|| {
        let room = the_room(cx, Some(fixtures::WINDOWS));
        let incoming = file_from(&room, "mac.toml", fixtures::MAC, Platform::Mac);
        choose(cx, &room, &incoming);
        let says = sheet_says(cx, &room);
        assert!(says.contains("file: mac.toml; from mac; here windows"), "{says}");
        assert!(says.contains("row next-tab: unticked;") && says.contains("note: Command on a Mac is Control here"), "{says}");
        assert!(says.contains("row font_family: ticked;"), "{says}");
        assert!(!says.contains(SENTINEL), "{says}");
        assert_eq!(room.place.text().as_deref(), Some(fixtures::WINDOWS));
    });
}

#[gpui_kit::test]
fn a_file_that_is_no_settings_file_is_refused_and_none_of_what_it_says_is_repeated(cx: &mut TestAppContext) {
    let room = the_room(cx, Some(fixtures::MAC));
    let write = |name: &str, bytes: &[u8]| {
        let path = folder(&room).join(name);
        std::fs::write(&path, bytes).expect("the file is written");
        path
    };
    let other = write("other.toml", b"format = \"something-else\"\nversion = 1\ntoken = \"SENTINEL-token\"\n");
    let newer = write("newer.toml", b"format = \"cursio-settings\"\nversion = 99\nfrom = \"mac\"\ntoken = \"SENTINEL-token\"\n");
    let big = write("big.toml", &vec![b'#'; 70 * 1024]);
    let broken = write("broken.toml", b"format = \"cursio-settings\"\nversion = 1\nfrom = \"mac\"\n[appearance\ntoken = \"SENTINEL-token\"\n");
    let binary = write("binary.toml", &[0xff, 0xfe, 0x00, 0x80]);
    for (path, words) in [
        (other, "This is not a Cursio settings file"),
        (newer, "This file is from a newer Cursio"),
        (big, "This file is too big to be a settings file"),
        (broken, "This file has a mistake at line"),
        (binary, "This file cannot be read as a settings file"),
        (folder(&room), "This file cannot be read as a settings file"),
    ] {
        choose(cx, &room, &path);
        let says = sheet_says(cx, &room);
        assert!(says.contains("transfer sheet: failed") && says.contains(&format!("problem: {words}")), "{path:?}: {says}");
        assert!(!says.contains(SENTINEL), "{path:?}: nothing of what the file says is repeated: {says}");
        press(cx, &room, "transfer-close");
        assert!(!sheet_says(cx, &room).contains("transfer sheet"));
    }
    assert_eq!(room.place.text().as_deref(), Some(fixtures::MAC), "no file that was refused changed the settings");
}

#[gpui_kit::test]
fn escape_puts_the_sheet_away_and_nothing_is_written(cx: &mut TestAppContext) {
    let room = the_room(cx, Some(fixtures::MAC));
    open_export(cx, &room);
    assert!(sheet_says(cx, &room).contains("transfer sheet: export"));
    hit_key(cx, &room, "escape");
    assert!(!sheet_says(cx, &room).contains("transfer sheet"));
    assert_eq!(room.place.text().as_deref(), Some(fixtures::MAC));
}
