//! The note of an element picked on the person's own page, as the draft of the Thread beside the page keeps it. The page is zoomed to a step that is not 1 and has the width of a preset, so the window that its
//! script reads for itself is a size that no preset is. The pick is a chip of the Thread that takes it with that window in it, and the draft of the Thread on the disk has it once: after the page is loaded again,
//! after a word of the page's script that comes when the page has been left, and after a restart. A window of the test platform with a stand-in for the system's web view (`scene_tests.rs`) and two Threads
//! beside the Browser; no page runs, no agent runs and nothing is opened. On the Mac, where the pick is made.
use super::super::annotate_spoken_tests::{keyboard_to, make_a_thread};
use super::super::annotating_tests::{chat_of, toggle};
use super::super::pick_note_tests::held;
use super::scene_tests::{stand_in, Scene, Went};
use super::width_note_tests::{its_window, say, tab_and_nonce, the_page_says_an_element_was_picked, zoom_to};
use super::width_tests::choose;
use super::*;
use crate::appearance::Appearance;
use crate::browser::annotate;
use crate::browser::native::model::Change;
use crate::browser::native::width::PageWidth;
use crate::chat_ui::ChatView;
use crate::config::BrowserView;
use crate::scrollsave::ChatDraft;
use crate::theme::Theme;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::float_window_tests::settle;
use crate::workspace::limit_continue_window_tests::no_accounts;
use crate::workspace::popover_kit as kit;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

const BASE: PaneId = 8400;
const ADDRESS: &str = "http://127.0.0.1:3000/";
const ELSEWHERE: &str = "http://127.0.0.1:3000/other";

/// A window whose tab has the person's own pages in the Browser (`base + 2`) and a Thread of Claude's on each side of it (`base` and `base + 1`).
fn with_two_threads(cx: &mut TestAppContext, base: PaneId) -> Scene {
    let (guard, handle, ws) = kit::window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        ws.config.browser_view = Some(BrowserView::Native);
        tab_of(&mut ws, &[base, base + 1, base + 2], "page", window, cx);
        ws.make_browser(base + 2, window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(2400.0), gpui_kit::px(900.0)));
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    make_a_thread(cx, &ws, base);
    make_a_thread(cx, &ws, base + 1);
    cx.update(|cx| ws.update(cx, |ws, _| ws.browser_being_reached()));
    let went = Rc::new(Went::default());
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_stand_in(stand_in(&went), window, cx))).expect("the window is open");
    settle(cx, handle);
    (guard, handle, ws, went)
}

/// A page that has loaded in the front tab, so that a pick can be asked of it.
fn a_loaded_page(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) -> TabId {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_navigate(ADDRESS.to_string(), window, cx))).expect("the window is open");
    let (tab, _) = tab_and_nonce(cx, ws);
    say(cx, ws, tab, Change::Url(ADDRESS.to_string()));
    say(cx, ws, tab, Change::Loading(false));
    settle(cx, handle);
    tab
}

/// The page is loaded again at its address.
fn loads_again(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, tab: TabId) {
    handle.update(cx, |_, _, cx| ws.update(cx, |ws, _| ws.browser_send(Cmd::Reload))).expect("the window is open");
    say(cx, ws, tab, Change::Loading(true));
    say(cx, ws, tab, Change::Url(ADDRESS.to_string()));
    say(cx, ws, tab, Change::Title("App".to_string()));
    say(cx, ws, tab, Change::Loading(false));
    settle(cx, handle);
}

/// The script of the pick says that an element was clicked, with the window that the page read for itself.
fn the_page_picks(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, window: (u32, u32)) {
    let (tab, nonce) = tab_and_nonce(cx, ws);
    let said = the_page_says_an_element_was_picked(&nonce, window);
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_script_said(tab, &said, cx)));
    settle(cx, handle);
}

/// The keyboard is in the Thread `pane`, the picker is turned on and the script is put in the page.
fn picker_on(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, pane: PaneId) {
    keyboard_to(cx, handle, ws, pane);
    toggle(cx, handle, ws);
    settle(cx, handle);
}

/// What the disk has of the draft of the Thread of `pane`: what a window that comes up after this one reads.
fn on_disk(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId, drafts: &std::path::Path) -> Option<ChatDraft> {
    let chat = chat_of(cx, ws, pane);
    let keys = cx.update(|cx| chat.read(cx).draft_keys_all(cx));
    crate::scrollsave::read_chat_draft_in(drafts, &keys)
}

/// The window is opened again over the same programs: the Thread of `pane` is made anew, and what it holds is what its draft on the disk gave it.
fn made_anew(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, pane: PaneId) -> Entity<ChatView> {
    let terminal = cx.update(|cx| ws.read(cx).panes[&pane].terminal.clone());
    let theme = Theme::new(Appearance::Dark);
    cx.update_window(handle, |_, window, cx| cx.new(|cx| ChatView::new(terminal.clone(), theme, "Menlo".into(), true, window, cx))).expect("the window is open")
}

#[gpui_kit::test]
fn an_element_picked_on_a_zoomed_page_stays_once_in_its_thread_through_a_reload_a_late_word_of_the_page_before_and_a_restart(cx: &mut TestAppContext) {
    let _store = no_accounts("note-reload-8400");
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("note-reload-8400");
    let (first, second) = (BASE, BASE + 1);
    let (_guard, handle, ws, went) = with_two_threads(cx, BASE);
    ChatView::forget_told();
    keyboard_to(cx, handle, &ws, second);
    let tab = a_loaded_page(cx, handle, &ws);
    choose(cx, handle, &ws, PageWidth::Phone);
    // At 67% a whole-point frame can read back as exactly 390. At 75% the preset needs 292.5 points, so either whole edge gives a different width.
    zoom_to(cx, handle, &ws, 0.75);
    let read = its_window(&went);
    assert_ne!(read.0, 390, "at this zoom the window that the page reads is not the width that was chosen");

    // The element is picked: it is a chip of the Thread that had the keyboard, with the window that the page read, and the disk has it.
    picker_on(cx, handle, &ws, second);
    the_page_picks(cx, handle, &ws, read);
    let one = held(cx, &ws, second);
    assert_eq!(one.len(), 1, "the element is one chip of the Thread that had the keyboard: {one:?}");
    let original = annotate::read_file(&one[0]).expect("the file under the chip is the element as it was read");
    assert_eq!((original.n, original.viewport, original.url.as_str()), (1, read, ADDRESS), "the chip keeps the window that the page read");
    assert!(held(cx, &ws, first).is_empty(), "the other Thread was given nothing");
    assert_eq!(on_disk(cx, &ws, second, drafts.path()).map(|draft| draft.files), Some(one.clone()), "the disk has the chip once");

    // The page is loaded again: the window it has is the one it had, and the chip is as it was.
    loads_again(cx, handle, &ws, tab);
    assert_eq!(its_window(&went), read, "a reload leaves the window the page has");
    assert_eq!(held(cx, &ws, second), one, "a reload leaves the one chip as it was");

    // The picker is on, the page moves on, and the script of the page that was left says its pick after: it is not a pick of the page that is there now.
    picker_on(cx, handle, &ws, second);
    let (tab, nonce) = tab_and_nonce(cx, &ws);
    say(cx, &ws, tab, Change::Url(ELSEWHERE.to_string()));
    say(cx, &ws, tab, Change::Loading(false));
    settle(cx, handle);
    let late = the_page_says_an_element_was_picked(&nonce, read);
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_script_said(tab, &late, cx)));
    settle(cx, handle);
    assert_eq!(held(cx, &ws, second), one, "the late word of a page that was left made no chip");
    assert!(held(cx, &ws, first).is_empty(), "and none in the other Thread");
    assert_eq!(on_disk(cx, &ws, second, drafts.path()).map(|draft| draft.files), Some(one.clone()), "the disk has the one chip still");

    // The person is back on the page at another zoom, and the next element is read in the window the page has now: each chip keeps its own.
    say(cx, &ws, tab, Change::Url(ADDRESS.to_string()));
    say(cx, &ws, tab, Change::Loading(false));
    settle(cx, handle);
    zoom_to(cx, handle, &ws, 1.5);
    let later = its_window(&went);
    assert_ne!(later, read, "the window is another one now");
    picker_on(cx, handle, &ws, second);
    the_page_picks(cx, handle, &ws, later);
    let two = held(cx, &ws, second);
    assert_eq!(two.len(), 2, "{two:?}");
    assert_eq!(two[0], one[0], "the first chip is the file it was, once");
    let notes: Vec<_> = two.iter().filter_map(|path| annotate::read_file(path)).collect();
    assert_eq!(notes.iter().map(|note| (note.n, note.viewport)).collect::<Vec<_>>(), [(1, read), (2, later)], "each note has the window it was read in");

    // The window is opened again over the same programs: the Thread that took the elements has both, once and in order; the other has none.
    let again = made_anew(cx, handle, &ws, second);
    let other = made_anew(cx, handle, &ws, first);
    cx.update(|cx| {
        assert_eq!(again.read(cx).attached(), two, "the restart brings both chips back, once");
        assert_eq!(again.read(cx).annotation_numbers(), [1, 2]);
        assert!(other.read(cx).attached().is_empty(), "the other Thread has none after the restart either");
    });
    assert!(ChatView::said_so().is_empty(), "nothing was sent");
}
