//! The Keyboard page (k3 of `build83_keys_layer`): a row for every command of the table, a key recorded in the place of another, Esc and Backspace
//! while it is recorded, a key that another command has (the page names it and asks), a recorded key that is not run, the warning of a key that
//! programs use (once), Reset and Restore all defaults, the page in a window of 410 points, and the search finding each command.
//!
//! The window's owner is not here: a pick is only heard (`listen`), and a test that wants the page to show what the file would say gives it that
//! config in the first place.

use super::welcome_settings::narrow;
use super::*;
use crate::keymap::table::{ROWS, row_of};
use std::cell::Cell;

/// A key as a person presses it, through the window's own dispatch: the interceptors first, then the bindings, then the listeners.
pub(super) fn hit(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_keystroke(crate::testkit::keys::parse(keys).expect("a keystroke"), cx);
    })
    .expect("the window is open");
    drawn(cx, handle);
}

/// A modifier pressed and let go alone, which is what GPUI tells the window as a key named for the modifier (`platform`, `alt`, `control`, `shift`).
pub(super) fn tap(cx: &mut TestAppContext, handle: AnyWindowHandle, key: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_keystroke(gpui_kit::Keystroke { modifiers: Default::default(), key: key.to_string(), key_char: None }, cx);
    })
    .expect("the window is open");
    drawn(cx, handle);
}

/// A press and a let-go on a control by its name, after the page is scrolled to show it: a press on the middle of a box that the body clips lands on
/// what is on top of it.
pub(super) fn touch(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) {
    for _ in 0..4 {
        let boxes = drawn_to(cx, handle, view, name);
        let (Some(spot), Some(body)) = (boxes.0.get(name).copied(), boxes.0.get("settings-body").copied()) else { panic!("{name} is not drawn") };
        if spot.y >= body.y && spot.y + spot.h <= body.y + body.h {
            break;
        }
        let delta = (spot.y + spot.h / 2.0) - (body.y + body.h / 2.0);
        cx.update(|cx| {
            let scroll = view.read(cx).scroll.clone();
            let at = scroll.offset();
            scroll.set_offset(gpui_kit::point(at.x, at.y - px(delta)));
        });
    }
    drawn(cx, handle);
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn"));
    super::press(cx, handle, x, y);
}

/// The page is taken so that the control called `name` is in sight, and the pointer is put on the middle of it (the `+` of a command is drawn for
/// the row that the pointer is on: `plus` and the tests of `shortcuts_calm` use it).
pub(super) fn point_at(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) {
    for _ in 0..4 {
        let boxes = drawn(cx, handle);
        let (spot, body) = (boxes.at(name), boxes.at("settings-body"));
        if spot.y >= body.y && spot.bottom() <= body.bottom() {
            break;
        }
        let delta = spot.middle() - (body.y + body.h / 2.0);
        cx.update(|cx| {
            let scroll = view.read(cx).scroll.clone();
            let at = scroll.offset();
            scroll.set_offset(gpui_kit::point(at.x, at.y - px(delta)));
        });
    }
    drawn(cx, handle);
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn"));
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position: gpui_kit::point(px(x), px(y)), pressed_button: None, modifiers: gpui_kit::Modifiers::none() }),
            cx,
        );
    })
    .expect("the window is open");
    drawn(cx, handle);
}

/// A press on the `+` of a command, as a person makes it: the pointer comes onto the row (its keys, which are there at rest) and the button
/// that is drawn for it is pressed where it is.
pub(super) fn plus(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, id: &str) {
    point_at(cx, handle, view, &format!("key-row-{id}"));
    touch(cx, handle, view, &format!("key-record-{id}"));
}

/// The window with the Keyboard page open, the keys of the app bound (a conflict is found by asking them) and the page given the keyboard.
pub(super) fn open(cx: &mut TestAppContext, config: &Config) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let (guard, handle, view) = settings_window(cx, Page::Shortcuts, config);
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| window.focus(&view.focus, cx))).expect("the window is open");
    drawn(cx, handle);
    (guard, handle, view)
}

/// What a file that gives these commands these keys says.
pub(super) fn given(text: &str) -> Config {
    Config::parse(text).unwrap_or_else(|error| panic!("{text}: {error}"))
}

pub(super) fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|word| word.to_string()).collect()
}

#[gpui_kit::test]
fn every_command_of_the_table_is_a_row_with_a_cap_for_each_of_its_keys_and_a_button_for_one_more(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    // What is drawn at rest is read for EVERY command from the one frame taken here: the page is hundreds of rows and a frame of it is what this
    // test costs (a hover and a frame for each command took about 100 s alone, over the gate's cap of 120 s), and none of these parts moves with the pointer.
    open_more(cx, handle, &view, crate::settings_ui::keyboard_page::MORE_ID);
    let boxes = drawn(cx, handle);
    for row in ROWS.iter() {
        let id = row.id;
        assert!(boxes.has(&format!("key-row-{id}")), "{id} is not a row of the page");
        assert!(boxes.has(&format!("settings-row-{}", crate::probe::slug(row.words, || "row".to_string()))), "{id}: the row has its name {:?}", row.words);
        let caps = crate::keymap::edit::tokens_of(row, &Default::default()).len();
        for at in 0..caps {
            assert_eq!(boxes.has(&format!("key-chord-{id}-{at}")), row.rebindable, "{id}: the cap of its key {at}");
        }
        assert!(!boxes.has(&format!("key-chord-{id}-{caps}")), "{id}: there is no cap beyond its {caps} keys");
        assert!(!boxes.has(&format!("key-reset-{id}")), "{id}: nothing is changed, so nothing is put back");
    }
    assert!(!boxes.has("key-restore-all"), "a window with the keys as they were given has nothing to restore");
    // The `+` is drawn for the row that the pointer is on (`shortcuts_calm` says it is not drawn at rest): put on a row, it is there for a command
    // that can be changed and for no other. That needs a hover and a frame for each row, so it is read for a sample: the two ends of the table, the
    // first command that cannot be changed, the first with two keys, and New tab.
    let mut sample: Vec<&crate::keymap::table::Row> = Vec::new();
    let picks = [
        ROWS.first(),
        ROWS.last(),
        ROWS.iter().find(|row| !row.rebindable),
        ROWS.iter().find(|row| crate::keymap::edit::tokens_of(row, &Default::default()).len() >= 2),
        row_of("new-tab"),
    ];
    for row in picks.into_iter().flatten() {
        if !sample.iter().any(|seen| seen.id == row.id) {
            sample.push(row);
        }
    }
    assert!(sample.len() <= 8, "the sample stays small, each of its rows is a hover and a frame of the whole page: {}", sample.len());
    for row in sample {
        let id = row.id;
        point_at(cx, handle, &view, &format!("key-row-{id}"));
        assert_eq!(drawn(cx, handle).has(&format!("key-record-{id}")), row.rebindable, "{id}: only a command that can be changed has the button that adds a key");
    }
}

#[gpui_kit::test]
fn a_key_is_recorded_in_the_place_of_another_and_what_is_picked_is_the_whole_new_list(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "key-chord-new-tab-0");
    assert!(said(cx, &view).contains("keys: recording new-tab (replacing 0)"), "{}", said(cx, &view));
    assert!(drawn(cx, handle).has("key-recording-new-tab"), "the cap is a box that waits for the keys");
    hit(cx, handle, "cmd-shift-x");
    assert!(!said(cx, &view).contains("recording new-tab"), "the recording ends with the key: {}", said(cx, &view));
    assert_eq!(*picked.borrow(), [Pick::Keys(vec![("new-tab", Some(words(&["cmd-shift-x"])))])]);
    // A second key is added with the plus and stands beside the first.
    picked.borrow_mut().clear();
    plus(cx, handle, &view, "new-tab");
    assert!(said(cx, &view).contains("keys: recording new-tab (adding)"), "{}", said(cx, &view));
    hit(cx, handle, "alt-cmd-j");
    assert_eq!(*picked.borrow(), [Pick::Keys(vec![("new-tab", Some(words(&["cmd-t", "alt-cmd-j"])))])]);
}

#[gpui_kit::test]
fn the_key_a_command_already_has_changes_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "key-chord-new-tab-0");
    hit(cx, handle, "cmd-t");
    assert!(picked.borrow().is_empty(), "the same key again is no change: {:?}", picked.borrow());
    assert!(!said(cx, &view).contains("recording"), "and the recording ends");
}

#[gpui_kit::test]
fn a_command_that_gets_the_tables_own_key_back_is_put_back_whole_and_nothing_of_it_is_left_in_the_file(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &given("[keys]\nnew-tab = [\"cmd-shift-x\"]\n"));
    let (picked, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "key-chord-new-tab-0");
    hit(cx, handle, "cmd-t");
    assert_eq!(*picked.borrow(), [Pick::Keys(vec![("new-tab", None)])], "the table's own keys are not written, they are taken out");
}

#[gpui_kit::test]
fn escape_leaves_the_key_as_it_was_and_backspace_takes_it_away(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "key-chord-new-tab-0");
    hit(cx, handle, "escape");
    assert!(!said(cx, &view).contains("recording"), "Esc ends it: {}", said(cx, &view));
    assert!(picked.borrow().is_empty(), "and changes nothing: {:?}", picked.borrow());
    touch(cx, handle, &view, "key-chord-new-tab-0");
    assert!(drawn(cx, handle).has("key-remove-new-tab"), "while a key is recorded over, a button takes it away");
    hit(cx, handle, "backspace");
    assert_eq!(*picked.borrow(), [Pick::Keys(vec![("new-tab", Some(Vec::new()))])], "a command with no key is written as an empty list");
    assert!(!said(cx, &view).contains("recording"));
    // The button does the same as the key.
    picked.borrow_mut().clear();
    touch(cx, handle, &view, "key-chord-new-tab-0");
    touch(cx, handle, &view, "key-remove-new-tab");
    assert_eq!(*picked.borrow(), [Pick::Keys(vec![("new-tab", Some(Vec::new()))])]);
}

#[gpui_kit::test]
fn a_plain_key_is_refused_with_its_reason_and_the_recording_goes_on(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    plus(cx, handle, &view, "new-tab");
    for plain in ["x", "shift-x", "enter", "space"] {
        hit(cx, handle, plain);
        assert!(said(cx, &view).contains("(refused: Hold"), "{plain} is not a shortcut of the window: {}", said(cx, &view));
        assert!(said(cx, &view).contains("keys: recording new-tab"), "{plain}: the recording goes on");
    }
    assert!(picked.borrow().is_empty(), "{:?}", picked.borrow());
    // A modifier alone is nobody's yet: it neither ends the recording nor says anything.
    hit(cx, handle, "shift");
    assert!(said(cx, &view).contains("keys: recording new-tab"));
    // A function key may stand alone (programs use it too, which the page says). F9 is one that the table gives to nobody: F6 is the key that
    // moves the keyboard to the next area now (`build99`), and it is asked about like any key that another command has (the test after this one).
    hit(cx, handle, "f9");
    assert_eq!(*picked.borrow(), [Pick::Keys(vec![("new-tab", Some(words(&["cmd-t", "f9"])))])]);
}

#[gpui_kit::test]
fn f6_is_the_next_areas_and_is_named_when_another_command_is_given_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    plus(cx, handle, &view, "new-tab");
    hit(cx, handle, "f6");
    assert!(picked.borrow().is_empty(), "nothing is written before the question is answered: {:?}", picked.borrow());
    assert!(said(cx, &view).contains("keys: asking whether new-tab takes F6 from focus-next-area"), "{}", said(cx, &view));
    touch(cx, handle, &view, "key-cancel-new-tab");
    // MENDED to the new fact (his A1119, `computers_empty.rs`): the line of the ssh agent is in the page's description on every page now and says `asking false`, so the question of a key is told by its own line.
    assert!(!said(cx, &view).contains("keys: asking") && picked.borrow().is_empty(), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn a_key_that_another_command_has_names_it_and_is_given_only_when_replace_is_pressed(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    plus(cx, handle, &view, "split-right");
    hit(cx, handle, "cmd-t");
    assert!(picked.borrow().is_empty(), "nothing is written before the question is answered: {:?}", picked.borrow());
    assert!(said(cx, &view).contains("keys: asking whether split-right takes \u{2318}T from new-tab"), "{}", said(cx, &view));
    let boxes = drawn(cx, handle);
    assert!(boxes.has("key-replace-split-right") && boxes.has("key-cancel-split-right"), "the page offers Replace and Cancel");
    // Cancel leaves everything as it is.
    touch(cx, handle, &view, "key-cancel-split-right");
    assert!(!said(cx, &view).contains("keys: asking") && picked.borrow().is_empty(), "{}", said(cx, &view));
    // Replace writes both commands in one pick: the other loses the key and this one gets it.
    plus(cx, handle, &view, "split-right");
    hit(cx, handle, "cmd-t");
    touch(cx, handle, &view, "key-replace-split-right");
    let mut mine = row_of("split-right").expect("a command").default_chords().iter().map(|chord| chord.to_string()).collect::<Vec<_>>();
    mine.push("cmd-t".to_string());
    assert_eq!(*picked.borrow(), [Pick::Keys(vec![("new-tab", Some(Vec::new())), ("split-right", Some(mine))])]);
    assert!(!said(cx, &view).contains("keys: asking"));
}

#[gpui_kit::test]
fn a_key_that_cannot_be_changed_is_not_offered_to_another_command(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    // Quote selection is fixed: its key stays, and a command that is given it is told that it is taken and cannot be.
    let quote = row_of("quote-selection").expect("a command");
    let key = quote.default_chords().first().expect("it has a key").to_string();
    plus(cx, handle, &view, "new-tab");
    hit(cx, handle, &key);
    // Mended to the new fact (b3920): Command-L is Quote the selection's in a Thread and Add to prompt's in a change, and neither can be changed here, so the page names the first of the two in the
    // table, whatever other command has keys in a place of its own. What this test is about, that it is told as taken and that no Replace is offered for it, is as it was.
    let told = said(cx, &view);
    assert!(told.contains("from quote-selection"), "{told}");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("key-cancel-new-tab") && !boxes.has("key-replace-new-tab"), "no Replace for a key that is not changed here");
    assert!(picked.borrow().is_empty());
}

/// MENDED to the new fact (his A1148c): the settings are a window of their own, and Command W is that window's own key (it asks for the window to be put away, `SettingsEvent::Close`) and no
/// longer reaches the app's `ClosePane` of a pane. What the test holds is the same: out of a recording the key does what it does, in a recording it is the page's and nothing is run.
#[gpui_kit::test]
fn a_recorded_key_is_not_run_by_the_window(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    let closed = Rc::new(Cell::new(0));
    let counted = closed.clone();
    let _asked = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &SettingsEvent, _| {
            if matches!(event, SettingsEvent::Close) {
                counted.set(counted.get() + 1);
            }
        })
    });
    // Control: out of a recording the key does what it does.
    hit(cx, handle, "cmd-w");
    assert_eq!(closed.get(), 1, "a press of Command W in this window asks for it to be put away");
    // In a recording it is the page's, whoever has it.
    plus(cx, handle, &view, "find");
    hit(cx, handle, "cmd-w");
    assert_eq!(closed.get(), 1, "a key that is recorded is not run");
    assert!(said(cx, &view).contains("asking whether find takes \u{2318}W from close-pane"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn a_key_that_programs_use_is_told_once_under_its_row_and_not_the_second_time(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    plus(cx, handle, &view, "new-tab");
    hit(cx, handle, "ctrl-j");
    let said_now = said(cx, &view);
    assert!(said_now.contains("keys: note under new-tab: \u{2303}J is a key that a shell or an editor in a pane uses too"), "{said_now}");
    // The same key for another command: the person knows by now.
    plus(cx, handle, &view, "find");
    assert!(!said(cx, &view).contains("note under new-tab"), "a new recording begins with no notes under any row: {}", said(cx, &view));
    hit(cx, handle, "ctrl-j");
    assert!(!said(cx, &view).contains("note under find"), "the second time it is not said again: {}", said(cx, &view));
    // Option alone is how a shell moves by a word: it is told too, once, and a key with Command is not.
    plus(cx, handle, &view, "find-next");
    hit(cx, handle, "alt-b");
    assert!(said(cx, &view).contains("note under find-next: \u{2325}B is a key"), "{}", said(cx, &view));
    plus(cx, handle, &view, "find-previous");
    hit(cx, handle, "cmd-shift-b");
    assert!(!said(cx, &view).contains("note under find-previous"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn a_changed_command_has_reset_and_the_page_has_restore_all_defaults_and_each_is_one_pick(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &given("[keys]\nnew-tab = [\"cmd-shift-x\"]\nquit = []\n"));
    let (picked, _listening) = listen(cx, &view);
    // The line that puts every key back stands behind `More`.
    let boxes = drawn_to(cx, handle, &view, "key-restore-all");
    assert!(boxes.has("key-reset-new-tab") && boxes.has("key-reset-quit"), "the commands that were changed have Reset");
    assert!(!boxes.has("key-reset-close-tab") && boxes.has("key-restore-all"), "and the others do not");
    assert!(boxes.has("key-chord-new-tab-0") && !boxes.has("key-chord-new-tab-1"), "the cap is the file's key, one of them");
    assert!(!boxes.has("key-chord-quit-0"), "a command with no key has no cap");
    touch(cx, handle, &view, "key-reset-new-tab");
    assert_eq!(*picked.borrow(), [Pick::Keys(vec![("new-tab", None)])]);
    // Restore asks first, as the Reset of the Browser does: the first press picks nothing, the press after it puts the keys back.
    touch(cx, handle, &view, "key-restore-all");
    assert_eq!(picked.borrow().len(), 1, "the first press asks and picks nothing");
    touch(cx, handle, &view, "key-restore-all");
    assert_eq!(picked.borrow()[1], Pick::KeysRestore);
}

/// b901: an entry that types a key is no command's key and Restore leaves it, so a file with only such entries has nothing to put back, and a
/// button that stayed would change nothing when it is pressed.
#[gpui_kit::test]
fn a_file_with_only_entries_that_type_a_key_has_nothing_to_restore(cx: &mut TestAppContext) {
    {
        let (_guard, handle, view) = open(cx, &given("[keys]\nsend-ctrl-u = \"cmd-shift-u\"\n"));
        open_more(cx, handle, &view, crate::settings_ui::keyboard_page::MORE_ID);
        assert!(!drawn(cx, handle).has("key-restore-all"), "no command has other keys than the table's");
    }
    let (_guard, handle, view) = open(cx, &given("[keys]\nsend-ctrl-u = \"cmd-shift-u\"\nnew-tab = [\"cmd-shift-x\"]\n"));
    open_more(cx, handle, &view, crate::settings_ui::keyboard_page::MORE_ID);
    assert!(drawn(cx, handle).has("key-restore-all"), "a command that was changed is something to restore");
}

#[gpui_kit::test]
fn what_the_file_says_wrongly_is_told_on_the_page_and_the_rest_of_it_still_works(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &given("[keys]\nnew-tab = [\"banana\"]\nfind = 5\nno-such-command = [\"cmd-j\"]\n"));
    let boxes = drawn(cx, handle);
    assert!(boxes.has("key-row-new-tab") && boxes.has("key-row-find"), "the rows are there");
    let said_now = said(cx, &view);
    assert!(said_now.contains("keys: new-tab = banana"), "{said_now}");
}

#[gpui_kit::test]
fn in_a_window_of_410_points_every_part_of_the_page_is_inside_the_body_and_a_button_has_room_for_a_finger(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = open(cx, &given("[keys]\nnew-tab = [\"cmd-shift-x\", \"ctrl-alt-cmd-left\"]\n"));
    let boxes = narrow(cx, handle, 410.0, 900.0);
    let body = boxes.at("settings-body");
    let mut seen = 0;
    for (name, spot) in boxes.0.iter().filter(|(name, _)| name.starts_with("key-")) {
        seen += 1;
        assert!(spot.x >= body.x - 0.5 && spot.right() <= body.right() + 0.5, "{name} {spot:?} sticks out of {body:?}");
        if name.starts_with("key-record-") || name.starts_with("key-reset-") || name.starts_with("key-restore-") {
            assert!(spot.w >= 24.0 - 0.5 && spot.h >= 24.0 - 0.5, "{name} {spot:?} is too small to press");
        }
    }
    assert!(seen > ROWS.len(), "the page is drawn: {seen}");
    // The words of a row keep a line to read in (the rule of every page).
    for (name, spot) in boxes.0.iter().filter(|(name, _)| name.starts_with("settings-row-")) {
        assert!(spot.w >= 120.0 - 0.5, "{name} is squeezed to {spot:?}");
    }
}

#[gpui_kit::test]
fn the_search_finds_every_command_by_its_name_and_the_page_by_what_it_is_for(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for row in ROWS.iter() {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(row.words, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let found: Vec<(Page, &'static str)> = cx.update(|cx| view.read(cx).results_shown.iter().map(|(page, title, _)| (*page, *title)).collect());
        // A command of a family (`Go to tab 1` to `Go to tab 9`) is found as the family, once.
        let want = crate::settings_ui::keyboard_page::family_label(row.id).unwrap_or(row.words);
        assert!(found.contains(&(Page::Shortcuts, want)), "{}: the search for its name finds {found:?}", row.id);
    }
    // `restore all` is not here: the row that restores every key is drawn, and so found, only once a key was changed (`keyboard_page::keys_changed`); at rest it would do nothing.
    for typed in ["keyboard", "rebind", "preset"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(typed, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let found: Vec<Page> = cx.update(|cx| view.read(cx).results_shown.iter().map(|(page, _, _)| *page).collect());
        assert!(found.contains(&Page::Shortcuts), "{typed:?} finds {found:?}");
    }
}

#[gpui_kit::test]
fn the_commands_of_a_family_are_one_result_of_a_search_and_a_press_on_it_goes_to_the_first_of_them(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.search.update(cx, |field, cx| field.clear(window, cx));
            view.type_search("tab", window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
    let found: Vec<(Page, &'static str)> = cx.update(|cx| view.read(cx).results_shown.iter().map(|(page, title, _)| (*page, *title)).collect());
    let numbered: Vec<&str> = found.iter().filter(|(page, title)| *page == Page::Shortcuts && title.starts_with("Go to tab ")).map(|(_, title)| *title).collect();
    assert_eq!(numbered, ["Go to tab 1-9"], "the nine commands that go to a tab are one result: {found:?}");
    assert_eq!(found.iter().filter(|(page, title)| *page == Page::Shortcuts && title.starts_with("Move tab ")).count(), 0, "the four that move a tab are one too: {found:?}");
    assert!(found.contains(&(Page::Shortcuts, "Move tab")), "{found:?}");
    // A press on the result goes to the row of the first of them.
    let at = found.iter().position(|result| *result == (Page::Shortcuts, "Go to tab 1-9")).expect("the family is a result");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(at, window, cx))).expect("the window is open");
    cx.update(|cx| {
        let view = view.read(cx);
        assert_eq!(view.page, Page::Shortcuts);
        assert_eq!(view.flash.as_ref().map(|flash| flash.title), Some("Go to tab 1"), "the row that is lit is the first of the family");
    });
}
