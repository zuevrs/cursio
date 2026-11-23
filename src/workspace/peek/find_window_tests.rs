//! The find of a change over the panes in a window of GPUI's test platform (b3573): a folder of the test's own with real git, the change over the panes, and the
//! keys pressed through the window's own dispatch. What is pinned: Command-F opens the bar of the change and not the pane behind it, with the keyboard in its field;
//! the words that are typed count the places and light the lines that say them; Enter and Command-G go through the places and the body goes to the one that is
//! looked at; Escape shuts the bar before it shuts the change; the keys of the change are left alone while the field has the keyboard; and a switch of the bar
//! reads the words again.

use super::more_tests::{Scene, frame, press, press_on, project};
use super::more_tests::{open, scene};
use super::*;
use crate::workspace::popover_kit::spots;
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;
use std::collections::BTreeSet;

/// What the find of the change that is looked at holds, read through `read`.
fn find_of<R>(cx: &mut TestAppContext, scene: &Scene, read: impl FnOnce(&find::Find) -> R) -> R {
    cx.update(|cx| read(&scene.workspace.read(cx).files.card.peek.as_ref().expect("a change is looked at").find))
}

/// Words typed into the field of the bar a letter at a time, as the keyboard delivers them (what was in the field is selected, so it is written over), and the frames after them.
fn typed(cx: &mut TestAppContext, scene: &Scene, words: &str) {
    cx.update_window(scene.handle, |_, window, cx| {
        let field = scene.workspace.read(cx).files.card.peek.as_ref().and_then(|peek| peek.find.field().cloned()).expect("the bar has a field");
        field.update(cx, |field, cx| field.select_all(window, cx));
        window.input(words, cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    frame(cx, scene);
    frame(cx, scene);
}

/// Which place of the change is looked at and how many places there are, as the bar counts them.
fn place(cx: &mut TestAppContext, scene: &Scene) -> (usize, usize) {
    find_of(cx, scene, |find| (find.number(), find.count()))
}

fn keyboard_in_the_field(cx: &mut TestAppContext, scene: &Scene) -> bool {
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.read(cx).peek_find_has_keyboard(window, cx)).expect("the window is open")
}

/// How far the body of the change is scrolled, in points.
fn scrolled(cx: &mut TestAppContext, scene: &Scene) -> f32 {
    cx.update(|cx| -f32::from(scene.workspace.read(cx).files.card.peek.as_ref().expect("a change is looked at").scroll.offset().y))
}

/// The cell of the place that is looked at is within what the body shows now. What the body shows is the box of its scroll handle: the box that the body is
/// named by moves with what it holds as the body is scrolled, so it is no measure of the view.
fn assert_in_view(cx: &mut TestAppContext, scene: &Scene, what: &str) {
    let current = spots(cx, scene.handle, "peek-find-current").get("peek-find-current").copied().expect("the place that is looked at is drawn");
    let (top, height) = cx.update(|cx| {
        let bounds = scene.workspace.read(cx).files.card.peek.as_ref().expect("a change is looked at").scroll.bounds();
        (f32::from(bounds.origin.y), f32::from(bounds.size.height))
    });
    assert!(current[1] >= top && current[1] + current[3] <= top + height, "{what} is in view: {current:?} in a body that begins at {top} and is {height} high");
}

/// A project whose file has every one of its first `changed` lines written over: the change is one piece of twice as many lines, far taller than the window.
fn tall(name: &str, count: usize, changed: usize) -> super::more_tests::Folder {
    let at: Vec<usize> = (1..=changed).collect();
    project(name, count, &at)
}

#[gpui_kit::test]
fn command_f_with_a_change_over_the_panes_opens_its_bar_with_the_keyboard_in_its_field(cx: &mut TestAppContext) {
    let folder = tall("find-open", 120, 60);
    let scene = scene(cx, folder.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, None);
    assert!(spots(cx, scene.handle, "peek-find").is_empty(), "no bar before it is asked for");
    press(cx, &scene, "cmd-f");
    let drawn = spots(cx, scene.handle, "peek-find");
    for name in ["peek-find-bar", "peek-find-input", "peek-find-count", "peek-find-close", "peek-find-case", "peek-find-word", "peek-find-regex"] {
        assert!(drawn.contains_key(name), "{name} is drawn; what is: {:?}", drawn.keys().collect::<Vec<_>>());
    }
    assert!(keyboard_in_the_field(cx, &scene), "the keyboard is in the field");
    assert!(find_of(cx, &scene, |find| find.is_open()));
    assert!(find_of(cx, &scene, |find| find.label().is_empty()), "nothing is asked yet, so the bar counts nothing");
}

#[gpui_kit::test]
fn the_bar_over_a_change_does_not_open_a_find_in_the_pane_behind_it(cx: &mut TestAppContext) {
    let folder = tall("find-behind", 120, 60);
    let scene = scene(cx, folder.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, None);
    press(cx, &scene, "cmd-f");
    let behind = cx.update(|cx| {
        let ws = scene.workspace.read(cx);
        ws.focused_pane().map(|pane| pane.view.read(cx).find.is_some()).unwrap_or(false)
    });
    assert!(!behind, "the terminal under the change has no bar of its own opened by the key");
}

#[gpui_kit::test]
fn words_that_are_typed_count_the_places_and_light_the_lines_that_say_them(cx: &mut TestAppContext) {
    let folder = tall("find-count", 120, 60);
    let scene = scene(cx, folder.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, None);
    press(cx, &scene, "cmd-f");
    typed(cx, &scene, "changed 5");
    // `changed 5`, `changed 50` to `changed 59`: eleven lines that were put in.
    assert_eq!(place(cx, &scene), (1, 11));
    let lit: BTreeSet<String> = spots(cx, scene.handle, "peek-find-hit-").into_keys().collect();
    assert_eq!(lit.len(), 11, "every line that says them is lit and none other: {lit:?}");
    assert!(spots(cx, scene.handle, "peek-find-current").contains_key("peek-find-current"), "and one of them is the one that is looked at");
    // Words that no line says: nothing is lit and the bar knows that nothing was found.
    typed(cx, &scene, "zzz");
    assert!(spots(cx, scene.handle, "peek-find-hit-").is_empty());
    assert!(find_of(cx, &scene, |find| find.nothing_found()));
}

#[gpui_kit::test]
fn the_body_goes_to_the_place_that_is_looked_at_and_enter_goes_through_the_places(cx: &mut TestAppContext) {
    let folder = tall("find-go", 220, 200);
    let scene = scene(cx, folder.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, None);
    assert_eq!(scrolled(cx, &scene), 0.0);
    press(cx, &scene, "cmd-f");
    // The last line that was put in is the only one that says `changed 200`: it is four hundred rows down, where no view of the body reaches.
    typed(cx, &scene, "changed 200");
    assert_eq!(find_of(cx, &scene, |find| find.count()), 1);
    assert!(scrolled(cx, &scene) > 1000.0, "the body went down to it: {}", scrolled(cx, &scene));
    assert_in_view(cx, &scene, "the place that says the words");
    // Enter with one place goes round to the same one, and the body stays with it.
    press(cx, &scene, "enter");
    assert_eq!(place(cx, &scene), (1, 1));
    // Words with many places: the place that was looked at says them too, so it stays the one that is looked at and the body does not jump away as the words
    // are typed on. Enter goes round from the last to the first and on from one to the next, Shift and Enter back, and the body follows each.
    typed(cx, &scene, "changed");
    let all = find_of(cx, &scene, |find| find.count());
    assert_eq!(all, 200);
    assert_eq!(place(cx, &scene), (all, all));
    press(cx, &scene, "enter");
    assert_eq!(place(cx, &scene), (1, all), "after the last is the first");
    assert_in_view(cx, &scene, "the first place");
    let first = find_of(cx, &scene, |find| find.current_hit().map(|hit| hit.at));
    press(cx, &scene, "enter");
    assert_eq!(place(cx, &scene), (2, all));
    press(cx, &scene, "shift-enter");
    assert_eq!(find_of(cx, &scene, |find| find.current_hit().map(|hit| hit.at)), first);
    press(cx, &scene, "shift-enter");
    assert_eq!(place(cx, &scene), (all, all), "before the first is the last");
    assert_in_view(cx, &scene, "the last place");
}

#[gpui_kit::test]
fn command_g_goes_on_through_the_places_and_opens_the_bar_where_it_is_shut(cx: &mut TestAppContext) {
    let folder = tall("find-g", 120, 60);
    let scene = scene(cx, folder.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, None);
    press(cx, &scene, "cmd-g");
    assert!(find_of(cx, &scene, |find| find.is_open()), "Command-G with no bar opens it, as the find of a terminal does");
    typed(cx, &scene, "changed 1");
    let all = find_of(cx, &scene, |find| find.count());
    assert!(all > 3, "{all}");
    press(cx, &scene, "cmd-g");
    assert_eq!(place(cx, &scene), (2, all));
    press(cx, &scene, "cmd-shift-g");
    assert_eq!(place(cx, &scene), (1, all));
}

#[gpui_kit::test]
fn escape_shuts_the_bar_before_it_shuts_the_change(cx: &mut TestAppContext) {
    let folder = tall("find-escape", 120, 60);
    let scene = scene(cx, folder.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, None);
    press(cx, &scene, "cmd-f");
    typed(cx, &scene, "changed");
    press(cx, &scene, "escape");
    assert!(!find_of(cx, &scene, |find| find.is_open()), "the bar is shut");
    assert!(spots(cx, scene.handle, "peek-find").is_empty(), "and nothing of it is drawn: no bar and no line lit");
    assert!(cx.update(|cx| scene.workspace.read(cx).files.card.peek.is_some()), "the change is still over the panes");
    assert!(!keyboard_in_the_field(cx, &scene));
    press(cx, &scene, "escape");
    assert!(cx.update(|cx| scene.workspace.read(cx).files.card.peek.is_none()), "the next Escape puts the change away");
}

#[gpui_kit::test]
fn the_keys_of_the_change_are_left_alone_while_the_field_has_the_keyboard(cx: &mut TestAppContext) {
    let folder = tall("find-keys", 120, 60);
    let scene = scene(cx, folder.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, None);
    press(cx, &scene, "cmd-f");
    // `j` scrolls the body by itself and `]` goes to the next file: with the words being typed they are letters of the words.
    press(cx, &scene, "j");
    press(cx, &scene, "pagedown");
    assert_eq!(scrolled(cx, &scene), 0.0, "the change did not take the keys of the field");
    assert!(cx.update(|cx| scene.workspace.read(cx).files.card.peek.is_some()));
    // Put away, the bar leaves them to the change again.
    press(cx, &scene, "escape");
    press(cx, &scene, "pagedown");
    assert!(scrolled(cx, &scene) > 0.0, "the keys of the change read it again");
}

#[gpui_kit::test]
fn the_switches_of_the_bar_read_the_words_again(cx: &mut TestAppContext) {
    let folder = tall("find-switch", 120, 60);
    let scene = scene(cx, folder.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, None);
    press(cx, &scene, "cmd-f");
    typed(cx, &scene, "CHANGED 5");
    assert_eq!(find_of(cx, &scene, |find| find.count()), 11, "capitals do not count at first");
    // The switch of the bar, pressed as the mouse presses it: capitals count now, and nothing says them.
    press_on(cx, &scene, "peek-find", "peek-find-case");
    assert!(find_of(cx, &scene, |find| find.options().case));
    assert_eq!(find_of(cx, &scene, |find| find.count()), 0);
    assert!(keyboard_in_the_field(cx, &scene), "the press on a switch leaves the keyboard in the field");
    // And Option with its letter turns it back.
    press(cx, &scene, "alt-c");
    assert!(!find_of(cx, &scene, |find| find.options().case));
    assert_eq!(find_of(cx, &scene, |find| find.count()), 11);
    press(cx, &scene, "alt-r");
    assert!(find_of(cx, &scene, |find| find.options().regex));
}

#[gpui_kit::test]
fn the_find_of_the_split_view_lights_the_lines_too(cx: &mut TestAppContext) {
    let folder = tall("find-split", 120, 60);
    let scene = scene(cx, folder.path(), true);
    open(cx, &scene, "f.txt", files::Mark::Modified, None);
    press(cx, &scene, "cmd-f");
    typed(cx, &scene, "changed 7");
    // `changed 7` and `changed 70` to `changed 79` do not exist in 60 lines: only the one.
    assert_eq!(find_of(cx, &scene, |find| find.count()), 1);
    let lit: Vec<String> = spots(cx, scene.handle, "peek-find-hit-").into_keys().collect();
    assert_eq!(lit.len(), 1, "{lit:?}");
    assert!(spots(cx, scene.handle, "peek-find-current").contains_key("peek-find-current"));
}
