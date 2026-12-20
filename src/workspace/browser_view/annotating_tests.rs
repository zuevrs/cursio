//! The Annotate button of the Browser from the window's side (`design55`): what the button says while there is no page, what a
//! press does while the picker is on (the point is asked of the browser and the page is given nothing), what the answers make (a chip with the next
//! number in the Thread in front, a numbered outline, a line in the foot and one in the pane's note, nothing said to the agent), Shift-click and Escape,
//! the outline that goes when its chip does, and the page that moves on. Real handlers of the Browser, in a window with a pane of the Browser on a live page
//! whose commands come out of a channel (as in `keys_tests`), and a tab of three panes: a shell in front, a Thread beside it when the test says, and the Browser.
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::browser::annotate::{Annotation, Outline, Rect};
#[cfg(unix)]
use crate::chat::Event as Told;
#[cfg(unix)]
use crate::chat_ui::ChatView;
#[cfg(unix)]
use crate::workspace::door_tests::{quiet_workspace, tab_of};
#[cfg(unix)]
use crate::workspace::popover_kit as kit;
#[cfg(unix)]
use gpui_kit::{AnyWindowHandle, TestAppContext};

#[cfg(unix)]
pub(super) type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, mpsc::Receiver<Cmd>, std::os::unix::net::UnixStream);

/// The page's window is 900 by 600 and the picture's place is that size, 100 points down from the top of the window: a point of the window is
/// the same point of the page, 100 higher. A draw of the window measures the place anew, so it is aimed again before each event that depends on it.
#[cfg(unix)]
pub(super) fn aim(ws: &mut Workspace) {
    ws.browser.asked = (900, 600);
    ws.browser.wanted = (900, 600);
    ws.browser.area.set((0.0, 100.0, 900.0, 600.0));
}

/// A live connection to a browser whose commands come out of a channel, and the other end of its socket.
#[cfg(unix)]
fn live() -> (Conn, mpsc::Receiver<Cmd>, std::os::unix::net::UnixStream) {
    let (out_stream, in_stream) = std::os::unix::net::UnixStream::pair().expect("a socket pair");
    let _ = in_stream.set_nonblocking(true);
    let (tx, rx) = mpsc::channel();
    let conn = Conn::Live(Live {
        link: Arc::new(Link::new(out_stream)),
        out: tx,
        queued: Arc::new(Mutex::new(VecDeque::new())),
        _reading: Task::ready(()),
    });
    (conn, rx, in_stream)
}

/// A window with a pane of the Browser (`base + 2`) on a live page and a tab of three panes: a shell in front (`base`), `base + 1` beside it, which is a Thread of
/// Claude's when `thread` says (the only pane that can take a chip) and a shell too when it does not, and the Browser.
#[cfg(unix)]
pub(super) fn open_page(cx: &mut TestAppContext, base: PaneId, thread: bool) -> Opened {
    let (conn, rx, in_stream) = live();
    let (guard, handle, view) = kit::window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[base, base + 1, base + 2], "page", window, cx);
        ws.browser.conn = conn;
        ws.browser.at = At { tab: 1, url: "http://127.0.0.1:3000/".into(), title: "App".into(), loading: false };
        ws.browser.used = true;
        // Mended to the NEW fact (build294, the Browser is a kind of pane): the card that these tests opened is gone, and `browser_follow` lets go of a browser that no
        // pane of the tab in front shows, so a live `conn` alone ended with the first frame ("Open a page first"). The third pane is the Browser; the keyboard stays
        // in the shell, which is in front, as in `keys_tests`.
        ws.make_browser(base + 2, window, cx);
        aim(&mut ws);
        ws
    });
    if thread {
        cx.update(|cx| {
            let terminal = view.read(cx).panes[&(base + 1)].terminal.clone();
            let told = [
                Told::Reset,
                Told::Hello { who: "Claude".into(), cwd: format!("/w/annotate-{base}"), ready: true, session: Some(format!("annotate-{base}")) },
                Told::Takes { image: true },
            ];
            terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
        });
        cx.run_until_parked();
    }
    (guard, handle, view, rx, in_stream)
}

/// The Annotate button is pressed.
#[cfg(unix)]
pub(super) fn toggle(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.toggle_browser_annotate(window, cx))).expect("the window is open");
}

/// The left button goes down on the page at a point of the window, by the card's own handler.
#[cfg(unix)]
pub(super) fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, at: (f32, f32), shift: bool) {
    handle
        .update(cx, |_, window, cx| {
            view.update(cx, |ws, cx| {
                aim(ws);
                let event = MouseDownEvent {
                    button: MouseButton::Left,
                    position: gpui_kit::point(px(at.0), px(at.1)),
                    modifiers: gpui_kit::Modifiers { shift, ..gpui_kit::Modifiers::none() },
                    click_count: 1,
                    first_mouse: false,
                };
                ws.browser_mouse_down(&event, window, cx);
            })
        })
        .expect("the window is open");
}

/// What the browser tells the window.
#[cfg(unix)]
pub(super) fn tell(cx: &mut TestAppContext, view: &Entity<Workspace>, header: Header) {
    cx.update(|cx| view.update(cx, |ws, cx| ws.browser_event(Event::Header(header), cx)));
}

#[cfg(unix)]
pub(super) fn the_button() -> Outline {
    Outline { label: "button#buy.cta".into(), rect: Rect { x: 24.0, y: 24.0, width: 240.0, height: 180.0 }, radius: 8.0, node: 7 }
}

#[cfg(unix)]
fn the_element(n: u32) -> Annotation {
    Annotation {
        element: format!("button#buy-{n}.cta"),
        html: format!("<button id=\"buy-{n}\">Buy {n}</button>"),
        rect: Rect { x: 24.0, y: 24.0, width: 240.0, height: 180.0 },
        viewport: (900, 600),
        url: "http://127.0.0.1:3000/".to_string(),
        ..Annotation::default()
    }
}

/// The browser answers a press with the element that was under it.
#[cfg(unix)]
pub(super) fn answer(cx: &mut TestAppContext, view: &Entity<Workspace>, n: u32) {
    tell(cx, view, Header::Annotated { annotation: Box::new(the_element(n)), outline: Outline { node: 7 + i64::from(n), ..the_button() } });
}

#[cfg(unix)]
pub(super) fn chat_of(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> Entity<ChatView> {
    cx.update(|cx| view.read(cx).panes[&pane].chat.clone().expect("a Thread"))
}

#[cfg(unix)]
pub(super) fn foot(ws: &Workspace) -> Option<String> {
    ws.browser.said.as_ref().map(|(said, _)| said.clone())
}

/// What the commands that the window sent since the last look are, of the three that the button's are.
#[cfg(unix)]
pub(super) fn asked_of_the_page(rx: &mpsc::Receiver<Cmd>) -> (Vec<Cmd>, Vec<Cmd>) {
    let all: Vec<Cmd> = rx.try_iter().collect();
    let annotate = all.iter().filter(|cmd| matches!(cmd, Cmd::AnnotateAt { .. } | Cmd::AnnotateHover { .. } | Cmd::AnnotateBoxes { .. })).cloned().collect();
    let page = all.iter().filter(|cmd| matches!(cmd, Cmd::InputMouse { .. } | Cmd::InputKey { .. } | Cmd::InputText { .. } | Cmd::InputWheel { .. })).cloned().collect();
    (annotate, page)
}

/// NEW FACT (his A1041a, «так select element я думал будет подсвечивать их»): a Browser opened by itself has no Thread beside it, and the button used to put `Open a Thread in this tab`
/// in the foot and never turn the picker on. It turns it on with a page alone (a Thread is not needed to point at an element), and the foot says what a click does there.
#[cfg(unix)]
#[gpui_kit::test]
fn with_no_thread_in_the_tab_the_picker_is_turned_on_and_the_foot_says_what_a_click_does(cx: &mut TestAppContext) {
    let (_guard, handle, view, rx, _peer) = open_page(cx, 7600, false);
    toggle(cx, handle, &view);
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(ws.browser.annotate.is_on(), "a page is all the picker needs");
        assert_eq!(foot(ws).as_deref(), Some(annotating::ON_FOOT_ALONE));
    });
    assert!(asked_of_the_page(&rx).0.is_empty(), "nothing is asked of the browser until the pointer is on the page");
}

#[cfg(unix)]
#[gpui_kit::test]
fn with_no_page_the_button_asks_for_an_address_and_says_why(cx: &mut TestAppContext) {
    let (_guard, handle, view, rx, _peer) = open_page(cx, 7610, true);
    cx.update(|cx| view.update(cx, |ws, _| ws.browser.at.url = String::new()));
    toggle(cx, handle, &view);
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(!ws.browser.annotate.is_on());
        assert_eq!(foot(ws).as_deref(), Some("Open a page first, then select an element of it"));
    });
    assert!(asked_of_the_page(&rx).0.is_empty());
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_press_of_the_button_lights_it_and_another_puts_it_out_and_the_other_two_ways_of_picking_are_let_go_of(cx: &mut TestAppContext) {
    let (_guard, handle, view, _rx, _peer) = open_page(cx, 7620, true);
    cx.update(|cx| view.update(cx, |ws, _| ws.browser.inspect_mode = true));
    toggle(cx, handle, &view);
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(ws.browser.annotate.is_on());
        assert!(!ws.browser.inspect_mode, "Inspect is let go of: the page is a picker of one kind at a time");
        let mut told = String::new();
        annotating::describe(&ws.browser, &mut told);
        assert!(told.contains("browser annotate: active"), "{told}");
    });
    toggle(cx, handle, &view);
    cx.update(|cx| assert!(!view.read(cx).browser.annotate.is_on(), "pressed again, it is out"));
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_press_while_picking_asks_the_browser_for_that_point_and_gives_the_page_no_click(cx: &mut TestAppContext) {
    let (_guard, handle, view, rx, _peer) = open_page(cx, 7630, true);
    toggle(cx, handle, &view);
    asked_of_the_page(&rx);
    press(cx, handle, &view, (120.0, 220.0), false);
    let (annotate, page) = asked_of_the_page(&rx);
    assert!(page.is_empty(), "the page got nothing of the press: {page:?}");
    match annotate.as_slice() {
        [Cmd::AnnotateAt { x, y }] => assert!((x - 120.0).abs() < 0.01 && (y - 120.0).abs() < 0.01, "the point of the page, not of the window: {x} {y}"),
        other => panic!("one ask for the point: {other:?}"),
    }
    cx.update(|cx| assert!(!view.read(cx).browser.annotate.is_on(), "a press that is not Shift-clicked ends the mode"));
    // The let-go of that press is the picker's too: the page was given no press, and is given no release.
    handle
        .update(cx, |_, _, cx| {
            view.update(cx, |ws, cx| {
                let up = MouseUpEvent { button: MouseButton::Left, position: gpui_kit::point(px(120.0), px(220.0)), modifiers: gpui_kit::Modifiers::none(), click_count: 1 };
                ws.browser_mouse_up(&up, cx);
            })
        })
        .expect("the window is open");
    assert!(asked_of_the_page(&rx).1.is_empty(), "no release for a press that the page never had");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_hand_that_presses_faster_than_the_page_is_read_is_given_four_asks_and_no_more(cx: &mut TestAppContext) {
    let (_guard, handle, view, rx, _peer) = open_page(cx, 7640, true);
    toggle(cx, handle, &view);
    asked_of_the_page(&rx);
    for _ in 0..6 {
        press(cx, handle, &view, (120.0, 220.0), true);
    }
    let asks = asked_of_the_page(&rx).0.iter().filter(|cmd| matches!(cmd, Cmd::AnnotateAt { .. })).count();
    assert_eq!(asks, 4);
    cx.update(|cx| assert!(view.read(cx).browser.annotate.is_on(), "Shift-clicks stay in the mode"));
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_answer_is_a_chip_with_the_next_number_and_an_outline_a_line_in_the_foot_and_the_pane_and_nothing_is_said(cx: &mut TestAppContext) {
    let (_guard, handle, view, _rx, _peer) = open_page(cx, 7650, true);
    let thread = 7651;
    ChatView::forget_told();
    toggle(cx, handle, &view);
    press(cx, handle, &view, (120.0, 220.0), false);
    answer(cx, &view, 1);
    let chat = chat_of(cx, &view, thread);
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(chat.read(cx).annotation_numbers(), [1]);
        assert_eq!(chat.read(cx).draft(cx), "", "nothing is written in the field");
        assert_eq!(ws.browser.annotate.numbers(), [1], "the element keeps a numbered outline");
        let said = foot(ws).expect("a line in the foot");
        assert!(said.starts_with("Added annotation 1 to the prompt (Claude"), "{said}");
        let note = ws.panes[&thread].note.as_ref().map(|note| note.text.clone());
        assert_eq!(note.as_deref(), Some(said.as_str()), "the pane of the Thread says the same");
        assert!(ChatView::said_so().is_empty(), "nothing was sent: {:?}", ChatView::said_so());
    });
    // An answer that nobody asked for (no press is waiting) is let go of.
    answer(cx, &view, 2);
    cx.update(|cx| {
        assert_eq!(chat.read(cx).annotation_numbers(), [1]);
        assert_eq!(view.read(cx).browser.annotate.numbers(), [1]);
    });
}

#[cfg(unix)]
#[gpui_kit::test]
fn shift_click_adds_another_and_stays_in_the_mode_and_escape_ends_it_once(cx: &mut TestAppContext) {
    let (_guard, handle, view, _rx, _peer) = open_page(cx, 7660, true);
    toggle(cx, handle, &view);
    press(cx, handle, &view, (120.0, 220.0), true);
    cx.update(|cx| assert!(view.read(cx).browser.annotate.is_on(), "Shift-click stays in the mode"));
    answer(cx, &view, 1);
    press(cx, handle, &view, (300.0, 320.0), true);
    answer(cx, &view, 2);
    let chat = chat_of(cx, &view, 7661);
    cx.update(|cx| {
        assert_eq!(chat.read(cx).annotation_numbers(), [1, 2]);
        assert_eq!(view.read(cx).browser.annotate.numbers(), [1, 2]);
    });
    // The outline under the pointer follows the browser's word while the mode is on, and what the browser says after it is let go of.
    tell(cx, &view, Header::AnnotateHover { outline: Some(the_button()) });
    cx.update(|cx| assert_eq!(view.read(cx).browser.annotate.hover.as_ref().map(|hover| hover.node), Some(7)));
    let ended = cx.update(|cx| view.update(cx, |ws, cx| ws.annotate_escape(cx)));
    assert!(ended, "Escape ended the mode");
    cx.update(|cx| {
        let annotate = &view.read(cx).browser.annotate;
        assert!(!annotate.is_on() && annotate.hover.is_none());
        assert_eq!(annotate.numbers(), [1, 2], "what was picked keeps its outline");
    });
    tell(cx, &view, Header::AnnotateHover { outline: Some(the_button()) });
    cx.update(|cx| assert!(view.read(cx).browser.annotate.hover.is_none(), "an answer after the end is nobody's"));
    let again = cx.update(|cx| view.update(cx, |ws, cx| ws.annotate_escape(cx)));
    assert!(!again, "a second Escape is somebody else's");
}

#[cfg(unix)]
#[gpui_kit::test]
fn taking_a_chip_off_lets_go_of_its_outline_and_the_numbers_go_on_from_the_greatest_that_is_left(cx: &mut TestAppContext) {
    let (_guard, handle, view, _rx, _peer) = open_page(cx, 7670, true);
    toggle(cx, handle, &view);
    press(cx, handle, &view, (120.0, 220.0), true);
    answer(cx, &view, 1);
    press(cx, handle, &view, (300.0, 320.0), true);
    answer(cx, &view, 2);
    let chat = chat_of(cx, &view, 7671);
    cx.update(|cx| chat.update(cx, |chat, cx| chat.take_off_annotation(1, cx)));
    cx.update(|cx| view.update(cx, |ws, cx| ws.annotate_prune(cx)));
    cx.update(|cx| {
        assert_eq!(chat.read(cx).annotation_numbers(), [2]);
        assert_eq!(view.read(cx).browser.annotate.numbers(), [2], "the outline of the chip that was taken off is gone, the other stays");
    });
    press(cx, handle, &view, (300.0, 320.0), true);
    answer(cx, &view, 3);
    cx.update(|cx| {
        assert_eq!(chat.read(cx).annotation_numbers(), [2, 3], "1 is not given again while 2 is in the field");
        assert_eq!(view.read(cx).browser.annotate.numbers(), [2, 3]);
    });
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_page_that_moves_on_ends_the_mode_and_drops_the_outlines_and_the_chips_stay_and_one_that_stays_does_not(cx: &mut TestAppContext) {
    let (_guard, handle, view, _rx, _peer) = open_page(cx, 7680, true);
    toggle(cx, handle, &view);
    press(cx, handle, &view, (120.0, 220.0), true);
    answer(cx, &view, 1);
    let chat = chat_of(cx, &view, 7681);
    // The same page says where it is again: nothing is lost.
    tell(cx, &view, Header::State { tab: 1, url: "http://127.0.0.1:3000/".into(), title: "App".into(), loading: false });
    cx.update(|cx| {
        let annotate = &view.read(cx).browser.annotate;
        assert!(annotate.is_on() && annotate.numbers() == [1]);
    });
    // Another address: the picker is out and the outlines are gone, for they were of the old page; the chips hold what was read and stay.
    tell(cx, &view, Header::State { tab: 1, url: "http://127.0.0.1:3000/other".into(), title: "Other".into(), loading: false });
    cx.update(|cx| {
        let annotate = &view.read(cx).browser.annotate;
        assert!(!annotate.is_on());
        assert!(annotate.numbers().is_empty());
        assert_eq!(chat.read(cx).annotation_numbers(), [1]);
    });
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_address_that_the_cards_own_field_wrote_ahead_of_the_picture_still_drops_the_outlines(cx: &mut TestAppContext) {
    let (_guard, handle, view, _rx, _peer) = open_page(cx, 7700, true);
    toggle(cx, handle, &view);
    press(cx, handle, &view, (120.0, 220.0), false);
    answer(cx, &view, 1);
    // The address field puts the new address into the card's state at once; the first state of the browser then says the same address, and
    // the page the pick was made on is the one to compare with, not the address before that state.
    cx.update(|cx| view.update(cx, |ws, _| ws.browser.at.url = "http://127.0.0.1:3000/typed".into()));
    tell(cx, &view, Header::State { tab: 1, url: "http://127.0.0.1:3000/typed".into(), title: "Typed".into(), loading: false });
    cx.update(|cx| assert!(view.read(cx).browser.annotate.numbers().is_empty(), "the outlines were of another page"));
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_card_put_away_and_shown_again_keeps_the_outlines_while_the_page_is_the_same_and_drops_them_when_it_is_not(cx: &mut TestAppContext) {
    let (_guard, handle, view, _rx, _peer) = open_page(cx, 7710, true);
    toggle(cx, handle, &view);
    press(cx, handle, &view, (120.0, 220.0), false);
    answer(cx, &view, 1);
    cx.update(|cx| view.update(cx, |ws, cx| ws.browser_end(cx)));
    cx.update(|cx| {
        let annotate = &view.read(cx).browser.annotate;
        assert!(!annotate.is_on(), "the picker does not outlive the card");
        assert_eq!(annotate.numbers(), [1], "what was picked keeps its outline for when the card is shown again");
    });
    // The card is shown again (a new connection to the same browser) and its first state names the same page: nothing is lost.
    let (conn, _rx2, _peer2) = live();
    cx.update(|cx| view.update(cx, |ws, _| ws.browser.conn = conn));
    tell(cx, &view, Header::State { tab: 1, url: "http://127.0.0.1:3000/".into(), title: "App".into(), loading: false });
    cx.update(|cx| assert_eq!(view.read(cx).browser.annotate.numbers(), [1]));
    // It names another one: the outlines were of the old page.
    tell(cx, &view, Header::State { tab: 1, url: "http://127.0.0.1:3000/elsewhere".into(), title: "Elsewhere".into(), loading: false });
    cx.update(|cx| assert!(view.read(cx).browser.annotate.numbers().is_empty()));
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_element_that_could_not_be_read_is_told_in_the_foot_and_the_next_press_is_asked_as_the_first_was(cx: &mut TestAppContext) {
    let (_guard, handle, view, rx, _peer) = open_page(cx, 7690, true);
    toggle(cx, handle, &view);
    press(cx, handle, &view, (120.0, 220.0), true);
    tell(cx, &view, Header::AnnotateMiss { text: "The element went away before it could be read".into() });
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(foot(ws).as_deref(), Some("The element went away before it could be read"));
        assert!(ws.browser.annotate.numbers().is_empty() && ws.browser.annotate.is_on(), "no chip, and the picker stays as it was");
    });
    asked_of_the_page(&rx);
    press(cx, handle, &view, (120.0, 220.0), true);
    assert_eq!(asked_of_the_page(&rx).0.iter().filter(|cmd| matches!(cmd, Cmd::AnnotateAt { .. })).count(), 1);
}
