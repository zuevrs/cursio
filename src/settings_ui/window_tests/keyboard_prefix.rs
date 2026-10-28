//! The prefix on the Keyboard page (k5 of `build83_keys_layer`): the row that sets it, a key after it recorded by pressing the prefix and then the key,
//! a key after the prefix that another command has, tmux as a preset, Restore all defaults taking the prefix away, and the page in a window of 410
//! points with the prefix set.
//!
//! As in the other tests of the page, a pick is only heard: a test that wants the page to show a prefix gives it that config in the first place.

use super::keyboard_page::{given, hit, open, touch, words};
use super::welcome_settings::narrow;
use super::*;

fn with_prefix() -> Config {
    given("keymap_prefix = \"ctrl-b\"\n")
}

/// A modifier pressed and let go alone, which is what GPUI tells the window as a key named for the modifier.
fn tap(cx: &mut TestAppContext, handle: AnyWindowHandle, key: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_keystroke(gpui_kit::Keystroke { modifiers: Default::default(), key: key.to_string(), key_char: None }, cx);
    })
    .expect("the window is open");
    drawn(cx, handle);
}

#[gpui_kit::test]
fn the_prefix_is_off_to_begin_with_and_a_shortcut_pressed_over_the_plus_becomes_the_prefix(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("key-row-prefix") && boxes.has("key-record-prefix") && boxes.has("settings-row-prefix"), "the row of the prefix is there");
    assert!(!boxes.has("key-chord-prefix-0") && !boxes.has("key-reset-prefix"), "no prefix, so no cap and nothing to turn off");
    touch(cx, handle, &view, "key-record-prefix");
    assert!(said(cx, &view).contains("keys: recording prefix (adding)"), "{}", said(cx, &view));
    // A plain key would take typing from the program in a pane: it is refused, and the recording goes on.
    hit(cx, handle, "c");
    assert!(said(cx, &view).contains("refused"), "{}", said(cx, &view));
    assert!(picked.borrow().is_empty());
    hit(cx, handle, "ctrl-b");
    assert_eq!(*picked.borrow(), [Pick::KeymapPrefix(Some("ctrl-b".to_string()))]);
    assert!(!said(cx, &view).contains("recording"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn a_prefix_that_is_set_has_its_cap_and_is_recorded_over_or_turned_off(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &with_prefix());
    let (picked, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("key-chord-prefix-0") && boxes.has("key-reset-prefix") && !boxes.has("key-record-prefix"));
    assert!(said(cx, &view).contains("keys: prefix = ctrl-b"), "{}", said(cx, &view));
    touch(cx, handle, &view, "key-reset-prefix");
    assert_eq!(*picked.borrow(), [Pick::KeymapPrefix(None)]);
    picked.borrow_mut().clear();
    touch(cx, handle, &view, "key-chord-prefix-0");
    assert!(said(cx, &view).contains("keys: recording prefix (replacing 0)"), "{}", said(cx, &view));
    assert!(drawn(cx, handle).has("key-remove-prefix"), "while it is recorded over, a button turns it off");
    hit(cx, handle, "ctrl-a");
    assert_eq!(*picked.borrow(), [Pick::KeymapPrefix(Some("ctrl-a".to_string()))]);
    picked.borrow_mut().clear();
    touch(cx, handle, &view, "key-chord-prefix-0");
    hit(cx, handle, "backspace");
    assert_eq!(*picked.borrow(), [Pick::KeymapPrefix(None)]);
    picked.borrow_mut().clear();
    touch(cx, handle, &view, "key-chord-prefix-0");
    hit(cx, handle, "escape");
    assert!(picked.borrow().is_empty() && !said(cx, &view).contains("recording"));
}

#[gpui_kit::test]
fn with_a_prefix_a_command_has_a_cap_for_its_key_after_it_and_one_is_added_by_pressing_the_prefix_and_then_the_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &with_prefix());
    let (picked, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("key-chord-new-tab-0") && boxes.has("key-chord-new-tab-1"), "its own key and the one after the prefix");
    assert!(!boxes.has("key-reset-new-tab"), "the keys after the prefix are the table's own once a prefix is set: nothing is changed");
    touch(cx, handle, &view, "key-record-new-tab");
    hit(cx, handle, "ctrl-b");
    assert!(said(cx, &view).contains("keys: recording new-tab (adding, after the prefix)"), "{}", said(cx, &view));
    assert!(picked.borrow().is_empty(), "the prefix alone writes nothing");
    hit(cx, handle, "t");
    assert_eq!(*picked.borrow(), [Pick::Keys(vec![("new-tab", Some(words(&["cmd-t", "prefix c", "prefix t"])))])]);
}

#[gpui_kit::test]
fn the_key_after_the_prefix_is_recorded_over_taken_away_or_left(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &with_prefix());
    let (picked, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "key-chord-new-tab-1");
    assert!(said(cx, &view).contains("keys: recording new-tab (replacing 1, after the prefix)"), "{}", said(cx, &view));
    // A plain letter is a key after the prefix (it is no shortcut of its own); a modifier alone is not one.
    tap(cx, handle, "shift");
    assert!(said(cx, &view).contains("recording new-tab"), "a modifier alone leaves the recording on");
    hit(cx, handle, "q");
    assert_eq!(*picked.borrow(), [Pick::Keys(vec![("new-tab", Some(words(&["cmd-t", "prefix q"])))])]);
    picked.borrow_mut().clear();
    touch(cx, handle, &view, "key-chord-new-tab-1");
    hit(cx, handle, "backspace");
    assert_eq!(*picked.borrow(), [Pick::Keys(vec![("new-tab", Some(words(&["cmd-t"])))])]);
    picked.borrow_mut().clear();
    touch(cx, handle, &view, "key-chord-new-tab-1");
    hit(cx, handle, "escape");
    assert!(picked.borrow().is_empty() && !said(cx, &view).contains("recording"));
}

#[gpui_kit::test]
fn a_key_after_the_prefix_that_another_command_has_is_asked_about_and_replaced_on_a_yes(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &with_prefix());
    let (picked, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "key-record-zoom-pane");
    hit(cx, handle, "ctrl-b");
    hit(cx, handle, "c");
    assert!(said(cx, &view).contains("keys: asking whether zoom-pane takes Prefix C from new-tab"), "{}", said(cx, &view));
    assert!(picked.borrow().is_empty(), "nothing is written before the answer");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("key-replace-zoom-pane") && boxes.has("key-cancel-zoom-pane"));
    touch(cx, handle, &view, "key-replace-zoom-pane");
    assert_eq!(
        *picked.borrow(),
        [Pick::Keys(vec![("new-tab", Some(words(&["cmd-t"]))), ("zoom-pane", Some(words(&["cmd-shift-enter", "prefix z", "prefix c"])))])]
    );
}

#[gpui_kit::test]
fn the_prefix_row_says_what_the_prefix_takes_from_the_program_in_a_pane(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = open(cx, &with_prefix());
    // The words are the row's detail: the key, what it means to a shell, and that pressing it twice sends it.
    let detail = view.read_with(cx, |view, _| view.key_prefix_detail().0.to_string());
    assert!(detail.contains("\u{2303}B means back one character") && detail.contains("press it twice to send it"), "{detail}");
    let other = Config::parse("keymap_prefix = \"ctrl-space\"\n").expect("a config");
    view.update(cx, |view, _| view.config = other);
    let detail = view.read_with(cx, |view, _| view.key_prefix_detail().0.to_string());
    assert!(detail.contains("a program in a pane no longer gets it") && !detail.contains("means"), "{detail}");
}

#[gpui_kit::test]
fn tmux_is_a_preset_and_applying_it_sets_the_prefix(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    assert!(drawn(cx, handle).has("key-preset-tmux"));
    touch(cx, handle, &view, "key-preset-tmux");
    let now = said(cx, &view);
    assert!(now.contains("keys: looking at tmux: The prefix becomes \u{2303}B; 14 commands change; "), "{now}");
    assert!(picked.borrow().is_empty(), "looking writes nothing");
    touch(cx, handle, &view, "key-preset-apply");
    assert_eq!(*picked.borrow(), [Pick::KeymapPrefix(Some("ctrl-b".to_string()))], "the keys after the prefix are the table's own once it is set");
}

#[gpui_kit::test]
fn back_to_cursio_takes_the_prefix_away_with_the_keys_and_so_does_restore_all_defaults(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &with_prefix());
    let (picked, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "key-preset-cursio");
    assert!(said(cx, &view).contains("keys: looking at cursio: 14 commands go back to the keys Cursio gives; the prefix is taken away"), "{}", said(cx, &view));
    touch(cx, handle, &view, "key-preset-apply");
    assert_eq!(*picked.borrow(), [Pick::KeysRestore, Pick::KeymapPrefix(None)]);
    picked.borrow_mut().clear();
    assert!(drawn(cx, handle).has("key-restore-all"), "a prefix alone is something to restore");
    touch(cx, handle, &view, "key-restore-all");
    assert_eq!(*picked.borrow(), [Pick::KeysRestore, Pick::KeymapPrefix(None)]);
}

#[gpui_kit::test]
fn in_a_window_of_410_points_the_prefix_row_and_the_two_part_caps_stay_inside_the_body(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = open(cx, &given("keymap_prefix = \"ctrl-b\"\n[keys]\nnew-tab = [\"cmd-shift-x\", \"prefix c\", \"prefix %\"]\n"));
    let boxes = narrow(cx, handle, 410.0, 900.0);
    let body = boxes.at("settings-body");
    for name in ["key-row-prefix", "key-chord-prefix-0", "key-reset-prefix", "key-chord-new-tab-1", "key-chord-new-tab-2"] {
        let spot = boxes.at(name);
        assert!(spot.x >= body.x - 0.5 && spot.right() <= body.right() + 0.5, "{name} {spot:?} sticks out of {body:?}");
    }
    assert!(boxes.at("key-reset-prefix").w >= 24.0 - 0.5, "a button has room for a finger");
}

#[gpui_kit::test]
fn the_search_finds_the_prefix_and_tmux_on_the_keyboard_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for typed in ["prefix", "tmux", "chain"] {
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
