//! «Select element» of the Browser head says what it can do and does it (his A1039c and A1041a, 2026-11-21): the button is OFF only while there is no page (the quiet ink of a button that
//! cannot be used, no wash, and a tip that says why); a tab with no Thread, which is how a Browser is opened, is no reason to dim it: the picker turns on with a page alone, the foot says
//! what a click does there, and the click copies the element's words and says that there was no Thread to add it to; with a Thread nothing changes (a chip, the outline, `Added
//! annotation N`). The button's state is the picker's real state: a page that goes puts the picker out, and the foot goes on saying what to do while it is on. The windows are those of
//! `annotating_tests` (a live page whose commands come out of a channel, a tab of three panes) made wide enough for the Browser's head to hold its tools. What the kit cannot show is the
//! page itself (a real web view): the ring and the label that the picker's script draws over the page are the script's, read in `src/browser/native/pick.rs`'s own tests.
#[cfg(unix)]
use super::annotating::{self, Stand};
#[cfg(unix)]
use super::annotating_tests::{answer, asked_of_the_page, chat_of, foot, open_page, press, tell, the_button, toggle};
#[cfg(unix)]
use super::head_like_thread_tests::{frames, head_of, on_and_away, pointer_on};
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::workspace::popover_kit as kit;
#[cfg(unix)]
use gpui_kit::test::TestWindowExt as _;
#[cfg(unix)]
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// What the button wears in each state: the ink of a button of a head at rest (the pointer not on the box), lit, and OFF.
#[cfg(unix)]
struct Inks {
    rest: (Hsla, Option<Hsla>),
    lit: (Hsla, Option<Hsla>),
    off: (Hsla, Option<Hsla>),
}

#[cfg(unix)]
fn inks_of(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Inks {
    let theme = cx.update(|cx| view.read(cx).theme);
    // MENDED to the new fact: the off ink was `text_faint`, which stands within one level of the ink at rest (`annotating::off_ink`: the ink at rest as clear as what cannot be used is).
    Inks { rest: (theme.chrome_rest, Some(theme.text_dim)), lit: (theme.text, None), off: (annotating::off_ink(&theme), None) }
}

/// The window is wide enough for a head to hold the tools, the pointer is on the Browser's head, and what the button drew in the frames after it is read.
#[cfg(unix)]
fn button_ink(cx: &mut TestAppContext, handle: AnyWindowHandle, pane: PaneId) -> (Hsla, Option<Hsla>) {
    let (on, _) = on_and_away(head_of(cx, handle, pane));
    pointer_on(cx, handle, on);
    controls::forget_pictures();
    frames(cx, handle);
    *controls::pictures_drawn().get("browser-annotate").unwrap_or_else(|| panic!("the button is drawn in a wide head: {:?}", controls::pictures_drawn().keys().collect::<Vec<_>>()))
}

/// A window of `annotating_tests` (the Browser is its third pane, `base + 2`, the last quarter of the row) wide enough for the Browser's head to hold its tools: the window, the commands that come
/// out of it, and the page's end of the socket, which has to be kept for the test's length.
#[cfg(unix)]
type Wide = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, std::sync::mpsc::Receiver<Cmd>, std::os::unix::net::UnixStream, PaneId);

/// The window is `width` points wide, as the window itself knows it (`bounds_changed`: a resize alone leaves the viewport, and so the heads, as they were), and its frames are drawn.
#[cfg(unix)]
fn widen(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    frames(cx, handle);
    crate::widgets::advance_clock(std::time::Duration::from_millis(300));
    frames(cx, handle);
}

#[cfg(unix)]
fn wide_page(cx: &mut TestAppContext, base: PaneId, thread: bool) -> Wide {
    let (guard, handle, view, rx, peer) = open_page(cx, base, thread);
    // A quarter of this window is the Browser's pane: a head of about a thousand holds the four tools.
    widen(cx, handle, 4000.0);
    (guard, handle, view, rx, peer, base + 2)
}

#[cfg(unix)]
fn clipboard(cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
}

/// OFF is for no page: the ink of a button that cannot be used, the words of the tip that say why, a press that puts the keyboard in the address and says it in the foot.
#[cfg(unix)]
#[gpui_kit::test]
fn with_no_page_the_button_is_off_and_says_why(cx: &mut TestAppContext) {
    let (_guard, handle, view, _rx, _peer, browser) = wide_page(cx, 7700, true);
    cx.update(|cx| view.update(cx, |ws, _| ws.browser.at.url = String::new()));
    frames(cx, handle);
    let inks = inks_of(cx, &view);
    assert_eq!(button_ink(cx, handle, browser), inks.off, "no page: the quiet ink of a button that cannot be used");
    let (title, hint) = annotating::help(Stand::NeedsPage, true);
    assert_eq!((title, hint), ("Select an element", "Open a page first, then pick an element of it"), "the tip says why");
    let line = cx.update(|cx| view.read(cx).annotate_menu_line());
    assert!(!line.enabled && line.why_not == Some(hint) && !line.checked, "the line of the `...` is grey with the same reason");
    toggle(cx, handle, &view);
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(!ws.browser.annotate.is_on(), "a press does not turn the picker on over no page");
        assert_eq!(foot(ws).as_deref(), Some("Open a page first, then select an element of it"), "and the foot says what to do");
    });
}

/// NEW FACT (his A1041a): a Browser alone in its tab (no Thread beside it) has a button that is not dim; it says that a click copies, the picker turns on, the foot says what a click does, and
/// the click puts the element's words on the clipboard and says so.
#[cfg(unix)]
#[gpui_kit::test]
fn with_no_thread_the_button_is_ready_and_a_click_copies_the_element_and_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, view, rx, _peer, browser) = wide_page(cx, 7710, false);
    let inks = inks_of(cx, &view);
    assert_eq!(button_ink(cx, handle, browser), inks.rest, "a page is all it needs: not the ink of a button that cannot be used");
    assert_eq!(annotating::help(Stand::Ready, false).1, "Click an element to copy it", "the tip says what a click does here");
    let line = cx.update(|cx| view.read(cx).annotate_menu_line());
    assert!(line.enabled && line.why_not.is_none(), "and the line of the `...` can be used");

    toggle(cx, handle, &view);
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(ws.browser.annotate.is_on(), "the picker is on with a page alone");
        assert_eq!(foot(ws).as_deref(), Some(annotating::ON_FOOT_ALONE), "the foot says what a click does and how to stop");
    });
    assert_eq!(button_ink(cx, handle, browser), inks.lit, "the button is lit while it is");

    // The ring and the label follow the pointer: the browser says which element is under it, and the state that the window draws them from is held (a Thread is not asked for).
    asked_of_the_page(&rx);
    tell(cx, &view, Header::AnnotateHover { outline: Some(the_button()) });
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(ws.browser.annotate.hover, Some(the_button().bounded()), "the element under the pointer is outlined with no Thread");
        let mut told = String::new();
        annotating::describe(&ws.browser, &mut told);
        assert!(told.contains("browser annotate: active") && told.contains("browser annotate box: button#buy.cta"), "{told}");
    });

    // The click asks the browser for the element; its answer is copied.
    press(cx, handle, &view, (120.0, 220.0), false);
    assert!(matches!(asked_of_the_page(&rx).0.as_slice(), [Cmd::AnnotateAt { .. }]), "the press asked the browser for the element at that point");
    assert_eq!(clipboard(cx), None, "nothing is copied before the page answers");
    answer(cx, &view, 1);
    let copied = clipboard(cx).expect("the element's words are on the clipboard");
    assert!(copied.contains("<browser_annotations>") && copied.contains("button#buy-1.cta") && copied.contains("Buy 1"), "the words an agent is told, with the element in them: {copied}");
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(foot(ws).as_deref(), Some(annotating::COPIED_ALONE), "the foot says that it was copied and that there was no Thread to add it to");
        assert!(ws.browser.annotate.numbers().is_empty(), "no chip, so no numbered outline");
        assert!(!ws.browser.annotate.is_on(), "a click that is not Shift-clicked ends the mode");
    });
    assert_eq!(button_ink(cx, handle, browser), inks.rest, "and the button is at rest again");
}

/// With a Thread in the tab nothing changes: the click makes a chip with the next number in it, the clipboard is not touched, and the foot says what it said before.
#[cfg(unix)]
#[gpui_kit::test]
fn with_a_thread_the_click_adds_a_chip_as_it_did_and_copies_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view, rx, _peer, browser) = wide_page(cx, 7720, true);
    let inks = inks_of(cx, &view);
    assert_eq!(button_ink(cx, handle, browser), inks.rest);
    assert_eq!(annotating::help(Stand::Ready, true).1, "Click an element to add it to the Thread");
    toggle(cx, handle, &view);
    cx.update(|cx| assert_eq!(foot(view.read(cx)).as_deref(), Some(annotating::ON_FOOT), "with a Thread the foot says that a click adds the element to it"));
    assert_eq!(button_ink(cx, handle, browser), inks.lit);
    asked_of_the_page(&rx);
    press(cx, handle, &view, (120.0, 220.0), false);
    answer(cx, &view, 1);
    let chat = chat_of(cx, &view, 7721);
    cx.update(|cx| {
        assert_eq!(chat.read(cx).annotation_numbers(), vec![1], "the element is a chip of the Thread");
        assert_eq!(foot(view.read(cx)).as_deref(), Some("Added annotation 1 to the prompt (Claude)"));
        assert_eq!(view.read(cx).browser.annotate.numbers(), vec![1], "and it keeps its numbered outline");
    });
    assert_eq!(clipboard(cx), None, "nothing was copied");
}

/// The foot goes on saying what to do while the picker is on, after what it said at its start has outlived `SAID_FOR`, in the words of the Thread's presence at that moment.
#[cfg(unix)]
#[gpui_kit::test]
fn the_foot_goes_on_saying_what_to_do_while_the_picker_is_on_and_stops_with_it(cx: &mut TestAppContext) {
    let (_guard, handle, view, _rx, _peer, _browser) = wide_page(cx, 7730, true);
    toggle(cx, handle, &view);
    cx.update(|cx| view.update(cx, |ws, _| ws.browser.said = ws.browser.said.take().map(|(text, at)| (text, at.checked_sub(std::time::Duration::from_secs(60)).unwrap_or(at)))));
    cx.update(|cx| assert_eq!(view.read(cx).browser_foot(), Some((annotating::ON_FOOT.to_string(), super::Notice::Info)), "the notice is old, the picker is on: the standing words, and they are information"));
    toggle(cx, handle, &view);
    cx.update(|cx| assert_eq!(view.read(cx).browser_foot(), None, "the picker is off: the foot has nothing to say"));
}

/// The button is the picker's real state: a Thread that goes does not end the picker (a click copies from then on, and the words say so), and a page that goes does: the button is OFF at once.
#[cfg(unix)]
#[gpui_kit::test]
fn the_button_follows_the_real_state_a_thread_that_goes_changes_the_words_and_a_page_that_goes_puts_it_out(cx: &mut TestAppContext) {
    let (_guard, handle, view, _rx, _peer, browser) = wide_page(cx, 7740, true);
    let inks = inks_of(cx, &view);
    toggle(cx, handle, &view);
    assert_eq!(button_ink(cx, handle, browser), inks.lit);
    // The Thread leaves the tab (its pane is no leaf of it any more).
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let tab = ws.active;
            ws.tabs[tab].root = Node::Split { axis: Axis::Columns, ratio: 0.5, placed: false, first: Box::new(Node::Leaf(7740)), second: Box::new(Node::Leaf(7742)) };
            cx.notify();
        })
    });
    frames(cx, handle);
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(ws.browser.annotate.is_on(), "a picker that is on is not put out by a Thread that went");
        assert!(ws.annotate_thread().is_none());
        assert_eq!(annotating::help(Stand::On, ws.annotate_thread().is_some()).1, annotating::ON_FOOT_ALONE, "the words are those of a tab with no Thread now");
    });
    assert_eq!(button_ink(cx, handle, browser), inks.lit, "and the button is still lit");
    // The page goes: the picker is out and the button is OFF, with no press.
    cx.update(|cx| view.update(cx, |ws, _| ws.browser.at.url = String::new()));
    frames(cx, handle);
    cx.update(|cx| assert!(!view.read(cx).browser.annotate.is_on(), "no page: no picker"));
    assert_eq!(button_ink(cx, handle, browser), inks.off, "the button says so");
}

/// The line of the `...` that stands for the button is as ready as the button, and is checked while the picker is on.
#[cfg(unix)]
#[gpui_kit::test]
fn the_line_of_the_menu_is_checked_while_the_picker_is_on(cx: &mut TestAppContext) {
    let (_guard, handle, view, _rx, _peer, _browser) = wide_page(cx, 7750, false);
    let line = cx.update(|cx| view.read(cx).annotate_menu_line());
    assert!(line.enabled && !line.checked && line.label == "Select an element", "a page and no Thread: a line that can be pressed");
    toggle(cx, handle, &view);
    let line = cx.update(|cx| view.read(cx).annotate_menu_line());
    assert!(line.enabled && line.checked, "while the picker is on the line is checked");
}

/// The way in that the head's `...` gives: its line runs the same thing as the button (the keys do not matter, the probes do).
#[cfg(unix)]
#[gpui_kit::test]
fn the_menu_line_of_a_narrow_head_turns_the_picker_on_and_no_button_of_the_head_is_needed(cx: &mut TestAppContext) {
    let (_guard, handle, view, _rx, _peer, browser) = wide_page(cx, 7760, false);
    widen(cx, handle, 1700.0);
    let head = head_of(cx, handle, browser);
    assert!(head[2] < 600.0, "a quarter of a window of 1700 is a head that has no room for the tools: {head:?}");
    let (on, _) = on_and_away(head);
    pointer_on(cx, handle, on);
    assert!(!kit::spots(cx, handle, "browser-annotate").contains_key("browser-annotate"), "the head is too narrow for its tools: the button is not drawn");
    kit::click(cx, handle, "browser-", "browser-menu");
    frames(cx, handle);
    kit::click(cx, handle, "pane-menu-", "pane-menu-page-select");
    frames(cx, handle);
    cx.update(|cx| assert!(view.read(cx).browser.annotate.is_on(), "the line of the `...` turned the picker on"));
}