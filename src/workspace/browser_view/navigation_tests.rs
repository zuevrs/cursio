//! The back and forward buttons of a mouse (b271) in the page of the Browser: each does what the toolbar's arrow of that name does, and
//! the other buttons of a mouse do nothing new. A script cannot press a button 4 or 5 of a mouse (the harness has the three), so these
//! tests are the proof: the handler is called through the window's own input path with the events a mouse makes.
use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit as kit;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::NavigationDirection;
use gpui_kit::{AnyWindowHandle, InputEvent as _, TestAppContext};

#[test]
fn the_two_buttons_ask_what_the_arrows_ask_and_no_other_button_asks_anything() {
    assert_eq!(navigation_cmd(MouseButton::Navigate(NavigationDirection::Back)), Some(Cmd::Back));
    assert_eq!(navigation_cmd(MouseButton::Navigate(NavigationDirection::Forward)), Some(Cmd::Forward));
    for button in [MouseButton::Left, MouseButton::Right, MouseButton::Middle] {
        assert_eq!(navigation_cmd(button), None, "{button:?}");
    }
}

/// A window with the browser open in a pane, on a page that is live: the commands that the window sends come out of the receiver.
fn open_page(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, mpsc::Receiver<Cmd>, crate::os_socket::Stream) {
    let (guard, handle, rx, peer, _) = open_page_after(cx, false);
    (guard, handle, rx, peer)
}

/// The same, with the window itself as well, and with `after_a_tab` a tab that the person was in before the page's: the window's own Back has a place to go to from the page.
fn open_page_after(
    cx: &mut TestAppContext,
    after_a_tab: bool,
) -> (crate::probe::WindowGuard, AnyWindowHandle, mpsc::Receiver<Cmd>, crate::os_socket::Stream, Entity<Workspace>) {
    let (out_stream, in_stream) = crate::os_socket::Stream::pair().expect("a socket pair");
    let _ = in_stream.set_nonblocking(true);
    let (tx, rx) = mpsc::channel();
    let conn = Conn::Live(Live {
        link: Arc::new(Link::new(out_stream)),
        out: tx,
        queued: Arc::new(Mutex::new(VecDeque::new())),
        _reading: Task::ready(()),
    });
    let (guard, handle, view) = kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        if after_a_tab {
            tab_of(&mut ws, &[1], "one", window, cx);
            ws.note_place(false);
        }
        tab_of(&mut ws, &[7500], "page", window, cx);
        ws.active = ws.tabs.len() - 1;
        ws.browser.conn = conn;
        ws.browser.at = At { tab: 1, url: "http://127.0.0.1:3000/".into(), title: "App".into(), loading: false };
        // The pane of the tab in front is the Browser: the page is where the pane is.
        ws.make_browser(7500, window, cx);
        ws.note_place(false);
        ws
    });
    (guard, handle, rx, in_stream, view)
}

/// The pointer comes onto the head of the page's pane, and the frames after it are drawn: back, forward and reload are in the head only while it is there (his A1020).
fn on_the_head(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let head = kit::spots(cx, handle, "pane-head-")["pane-head-7500"];
    let position = gpui_kit::point(gpui_kit::px(head[0] + head[2] / 2.0), gpui_kit::px(head[1] + head[3] / 2.0));
    cx.update_window(handle, |_, window, cx| {
        let _ = window.dispatch_event(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: Default::default() }.to_platform_input(), cx);
        window.render_frame(cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// A press and a release of `button` at this point of the window, as a mouse makes them.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, button: MouseButton, (x, y): (f32, f32)) {
    let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(MouseDownEvent { button, position, modifiers: Default::default(), click_count: 1, first_mouse: false }.to_platform_input(), cx);
        window.dispatch_event(MouseUpEvent { button, position, modifiers: Default::default(), click_count: 1 }.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// What came out of the receiver since it was last looked at, of the two commands that are about the page's history.
fn history(rx: &mpsc::Receiver<Cmd>) -> Vec<Cmd> {
    rx.try_iter().filter(|cmd| matches!(cmd, Cmd::Back | Cmd::Forward)).collect()
}

#[gpui_kit::test]
fn the_buttons_of_a_mouse_send_what_the_toolbars_arrows_send(cx: &mut TestAppContext) {
    let (_guard, handle, rx, _peer) = open_page(cx);
    // The toolbar's arrows are drawn with the pointer on the head and not at rest (his A1020): it comes onto the head first, as a hand does before it presses one.
    on_the_head(cx, handle);
    let spots = kit::spots(cx, handle, "browser-");
    let [x, y, w, h] = *spots.get("browser-page").unwrap_or_else(|| panic!("the page is not drawn; what is: {:?}", spots.keys().collect::<Vec<_>>()));
    let middle = (x + w / 2.0, y + h / 2.0);
    assert!(spots.contains_key("browser-back") && spots.contains_key("browser-forward"), "the toolbar has its two arrows: {:?}", spots.keys().collect::<Vec<_>>());
    history(&rx);

    // What the arrows send is what the buttons are to send.
    kit::click(cx, handle, "browser-", "browser-back");
    kit::click(cx, handle, "browser-", "browser-forward");
    let by_arrows = history(&rx);
    assert_eq!(by_arrows, [Cmd::Back, Cmd::Forward], "the toolbar's arrows");

    press(cx, handle, MouseButton::Navigate(NavigationDirection::Back), middle);
    assert_eq!(history(&rx), [Cmd::Back], "the back button of a mouse");
    press(cx, handle, MouseButton::Navigate(NavigationDirection::Forward), middle);
    assert_eq!(history(&rx), [Cmd::Forward], "the forward button of a mouse");
    press(cx, handle, MouseButton::Navigate(NavigationDirection::Back), middle);
    press(cx, handle, MouseButton::Navigate(NavigationDirection::Forward), middle);
    assert_eq!(history(&rx), by_arrows, "the two buttons in a row send what the two arrows do");
}

#[gpui_kit::test]
fn a_button_pressed_off_the_page_does_not_go_back(cx: &mut TestAppContext) {
    let (_guard, handle, rx, _peer) = open_page(cx);
    let spots = kit::spots(cx, handle, "browser-");
    let [x, y, w, h] = *spots.get("browser-page").expect("the page is drawn");
    history(&rx);
    // Above the page, over the toolbar, the button of a mouse is not the page's.
    press(cx, handle, MouseButton::Navigate(NavigationDirection::Back), (x + w / 2.0, (y - 6.0).max(1.0)));
    assert_eq!(history(&rx), Vec::<Cmd>::new(), "pressed over the toolbar, which is not the page (page at {x} {y} {w} {h})");
}

#[gpui_kit::test]
fn a_button_over_the_page_is_the_pages_and_the_window_does_not_go_back_as_well(cx: &mut TestAppContext) {
    // The page's tab is the second place of the window, so the window's own Back would take the person to the tab before it.
    let (_guard, handle, rx, _peer, view) = open_page_after(cx, true);
    let spots = kit::spots(cx, handle, "browser-");
    let [x, y, w, h] = *spots.get("browser-page").expect("the page is drawn");
    history(&rx);
    assert!(view.read_with(cx, |ws, _| ws.nav_can(false)), "the window has a place to go back to");
    assert_eq!(view.read_with(cx, |ws, _| ws.active), 1, "the page's tab is in front");
    press(cx, handle, MouseButton::Navigate(NavigationDirection::Back), (x + w / 2.0, y + h / 2.0));
    assert_eq!(history(&rx), [Cmd::Back], "the page went back");
    assert_eq!(view.read_with(cx, |ws, _| ws.active), 1, "one press is one step, and it is the page's: the window did not go back to the tab before it as well");
}
