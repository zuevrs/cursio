//! Back and Forward in Settings (build104, t3): the two quiet buttons at the left of the head and ⌘[ and ⌘] walk over the pages that were visited,
//! a page reached by the search is a visit as a press on the sidebar is, a new visit after walking back drops what was ahead, and a field that has
//! the keyboard keeps its keys. Everything is pressed through the window's own input: the mouse on the controls by their names, the keys by
//! the window's dispatch with the app's keys bound (⌘[ and ⌘] are Previous and Next pane in the main window, and are not the keys of this one).

use super::*;

fn page(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Page {
    cx.update(|cx| view.read(cx).page)
}

fn visits(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    said(cx, view).lines().find(|line| line.contains("pages visited")).unwrap_or("").trim().to_string()
}

/// A key through the window's dispatch, the app's keys bound and the page's own place holding the keyboard.
fn key(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_keystroke(crate::testkit::keys::parse(keys).expect("a keystroke"), cx);
    })
    .expect("the window is open");
    drawn(cx, handle);
}

fn opened(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    // Mended to the new fact (build242, item 3): a window opens on General, the first page, where it opened on Appearance; the walk begins there, as one visit,
    // and where a check below says `Page::General` it said `Page::Appearance`, the page that the walk began on.
    let (guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| window.focus(&view.focus, cx))).expect("the window is open");
    drawn(cx, handle);
    (guard, handle, view)
}

#[gpui_kit::test]
fn a_window_that_has_just_opened_has_both_buttons_drawn_and_off(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("settings-back") && boxes.has("settings-forward"), "both buttons are in the head");
    // MENDED to the new fact (his A1148c): the window has no close sign of its own (the sheet's), so the buttons are read against the title: before it, on its line.
    let (back, forward, title) = (boxes.at("settings-back"), boxes.at("settings-forward"), boxes.at("settings-title"));
    assert!(back.x < forward.x && forward.x < title.x, "they are at the left of the head, the title after them: {back:?} {forward:?} {title:?}");
    assert!(same(back.middle(), forward.middle()) && same(back.middle(), title.middle()), "on one line with the title");
    assert_eq!(visits(cx, &view), "pages visited: 1, back no, forward no");
    // A press on a button that is off does nothing.
    click(cx, handle, "settings-back");
    click(cx, handle, "settings-forward");
    assert_eq!(page(cx, &view), Page::General);
}

#[gpui_kit::test]
fn the_buttons_walk_back_and_forward_over_the_pages_in_the_order_they_were_visited_and_are_off_at_the_ends(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    click(cx, handle, "page-terminal");
    click(cx, handle, "page-agents");
    assert_eq!(page(cx, &view), Page::Agents);
    assert_eq!(visits(cx, &view), "pages visited: 3, back yes, forward no");
    click(cx, handle, "settings-back");
    assert_eq!(page(cx, &view), Page::Terminal);
    assert_eq!(visits(cx, &view), "pages visited: 3, back yes, forward yes");
    click(cx, handle, "settings-back");
    assert_eq!(page(cx, &view), Page::General);
    assert_eq!(visits(cx, &view), "pages visited: 3, back no, forward yes");
    click(cx, handle, "settings-back");
    assert_eq!(page(cx, &view), Page::General, "Back is off at the first page");
    click(cx, handle, "settings-forward");
    click(cx, handle, "settings-forward");
    assert_eq!(page(cx, &view), Page::Agents);
    click(cx, handle, "settings-forward");
    assert_eq!(page(cx, &view), Page::Agents, "Forward is off at the last");
    assert_eq!(visits(cx, &view), "pages visited: 3, back yes, forward no", "walking added no visit");
}

#[gpui_kit::test]
fn a_new_visit_after_walking_back_drops_what_was_ahead(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    // Mended to the new fact (the fold `Advanced`): About stands behind it, so the fold is open before the page is pressed.
    open_list_fold(cx, &view);
    click(cx, handle, "page-terminal");
    click(cx, handle, "page-agents");
    click(cx, handle, "settings-back");
    click(cx, handle, "settings-back");
    click(cx, handle, "page-about");
    assert_eq!(visits(cx, &view), "pages visited: 2, back yes, forward no", "the two that were ahead are gone");
    click(cx, handle, "settings-back");
    assert_eq!(page(cx, &view), Page::General);
    click(cx, handle, "settings-forward");
    assert_eq!(page(cx, &view), Page::About);
    // A press on the row of the page that is open is no visit.
    click(cx, handle, "page-about");
    assert_eq!(visits(cx, &view), "pages visited: 2, back yes, forward no");
}

#[gpui_kit::test]
fn the_keys_walk_too_and_a_field_that_has_the_keyboard_keeps_them(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    click(cx, handle, "page-terminal");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| window.focus(&view.focus, cx))).expect("the window is open");
    key(cx, handle, "cmd-[");
    assert_eq!(page(cx, &view), Page::General, "⌘[ is Back");
    key(cx, handle, "cmd-]");
    assert_eq!(page(cx, &view), Page::Terminal, "⌘] is Forward");
    key(cx, handle, "cmd-]");
    assert_eq!(page(cx, &view), Page::Terminal, "and at the last page it does nothing");
    // The search field has the keyboard (⌘F). Mended to the new fact: the walk is the one thing the search does not keep, since ⌘[ and ⌘] are no keys of a line of text and the search is
    // where Back leaves a person who looks at results, who must be able to go Forward from there.
    key(cx, handle, "cmd-f");
    key(cx, handle, "cmd-[");
    assert_eq!(page(cx, &view), Page::General, "⌘[ walks from the search too");
    key(cx, handle, "cmd-]");
    assert_eq!(page(cx, &view), Page::Terminal, "and ⌘] brings it back");
    // With the other modifiers it is another key.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| window.focus(&view.focus, cx))).expect("the window is open");
    key(cx, handle, "cmd-shift-[");
    key(cx, handle, "alt-cmd-[");
    assert_eq!(page(cx, &view), Page::Terminal, "only the bare ⌘[ and ⌘] walk");
}

#[gpui_kit::test]
fn a_field_other_than_the_search_keeps_the_walk_keys_for_itself(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    click(cx, handle, "page-computers");
    assert_eq!(page(cx, &view), Page::Computers);
    super::keyboard_page::touch(cx, handle, &view, "this-mac-name-field");
    key(cx, handle, "cmd-[");
    assert_eq!(page(cx, &view), Page::Computers, "a field keeps its keys: only the search lets the walk through");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| window.focus(&view.focus, cx))).expect("the window is open");
    key(cx, handle, "cmd-[");
    assert_eq!(page(cx, &view), Page::General, "and with the keyboard in the window the same key walks");
}

#[gpui_kit::test]
fn a_page_that_the_search_took_the_window_to_is_a_visit_and_back_comes_from_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.type_search("key sequence hints", window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
    let found = cx.update(|cx| view.read(cx).results_shown.clone());
    let at = found.iter().position(|(page, ..)| *page == Page::Shortcuts).expect("the Keyboard page has it");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(at, window, cx))).expect("the window is open");
    drawn(cx, handle);
    assert_eq!(page(cx, &view), Page::Shortcuts);
    assert_eq!(visits(cx, &view), "pages visited: 2, back yes, forward no", "{}", said(cx, &view));
    click(cx, handle, "settings-back");
    assert_eq!(page(cx, &view), Page::General, "Back goes to where the search was started from");
}

#[gpui_kit::test]
fn a_hundred_visits_keep_thirty_two_and_the_window_is_as_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    for press in 0..100 {
        let name = if press % 2 == 0 { "page-terminal" } else { "page-agents" };
        click(cx, handle, name);
    }
    assert_eq!(visits(cx, &view), "pages visited: 32, back yes, forward no");
    let mut steps = 0;
    while cx.update(|cx| view.read(cx).visits.can_back()) && steps < 100 {
        click(cx, handle, "settings-back");
        steps += 1;
    }
    assert_eq!(steps, 31, "from the newest to the oldest that is kept");
    assert_eq!(visits(cx, &view), "pages visited: 32, back no, forward yes");
}
