//! `Open this page in your browser` (`t3` of `build97_p3_threads_browser_computers`). The block cannot see that a page asked for a passkey or a security key and
//! was refused: `Page.javascriptDialogOpening` is for alert, confirm and prompt (WebAuthn has no dialog of that kind), the `WebAuthn` domain says something only of a
//! virtual authenticator that handled a request, and the `NotAllowedError` is the page's own. So the way to the person's own browser is in the address bar of every
//! block that shows a page, and it hands over that page and only a page at a web address. The windows are GPUI's test platform; nothing here starts a browser.
use super::*;
#[cfg(unix)]
use crate::workspace::door_tests::{quiet_workspace, tab_of};
#[cfg(unix)]
use crate::workspace::popover_kit as kit;
#[cfg(unix)]
use gpui_kit::{AnyWindowHandle, TestAppContext};

#[test]
fn only_a_page_at_a_web_address_may_be_handed_to_the_system() {
    for fine in [
        "https://example.com/",
        "http://127.0.0.1:3000/login?next=%2F#top",
        "https://accounts.example.com/signin",
        "http://[::1]:8080/",
        "https://example.com:8443",
        "  https://example.com/a  ",
        "https://example.com/\u{85}",
    ] {
        assert_eq!(external_page(fine).as_deref(), Some(fine.trim()), "{fine:?}");
    }
    for refused in [
        "",
        "   ",
        "about:blank",
        "file:///etc/passwd",
        "javascript:alert(1)",
        "data:text/html,<script>alert(1)</script>",
        "chrome://settings",
        "ftp://example.com/",
        "cursio://anything",
        "shortcuts://run-shortcut?name=anything",
        "https://",
        "http:///path",
        "https://:80/",
        "https://user@example.com/",
        "https://example.com@elsewhere.example/",
        "https://exa mple.com/",
        "https://example.com/\nsecond",
        "https://example.com/\u{0}",
        "https://example.com/a\u{85}b",
        "HTTPS://EXAMPLE.COM/",
        "//example.com/",
        "example.com",
    ] {
        assert_eq!(external_page(refused), None, "{refused:?}");
    }
}

/// A window with the browser card open on the page at `url`: the commands that the window sends come out of the receiver.
#[cfg(unix)]
fn open_page(cx: &mut TestAppContext, url: &str) -> (crate::probe::WindowGuard, AnyWindowHandle, mpsc::Receiver<Cmd>, std::os::unix::net::UnixStream) {
    let (guard, handle, _view, rx, peer) = open_page_viewed(cx, url);
    (guard, handle, rx, peer)
}

/// The same, with the window's model too, for a test that tells the window what the browser says.
#[cfg(unix)]
fn open_page_viewed(
    cx: &mut TestAppContext,
    url: &str,
) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, mpsc::Receiver<Cmd>, std::os::unix::net::UnixStream) {
    let (out_stream, in_stream) = std::os::unix::net::UnixStream::pair().expect("a socket pair");
    let _ = in_stream.set_nonblocking(true);
    let (tx, rx) = mpsc::channel();
    let conn = Conn::Live(Live {
        link: Arc::new(Link::new(out_stream)),
        out: tx,
        queued: Arc::new(Mutex::new(VecDeque::new())),
        _reading: Task::ready(()),
    });
    let url = url.to_string();
    let (guard, handle, view) = kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[7500], "page", window, cx);
        let tab = ws.tabs[ws.active].id;
        ws.browser.conn = conn;
        ws.browser.at = At { tab: 1, url, title: "Sign in".into(), loading: false };
        ws.browser.used = true;
        ws.browser.window_open = true;
        ws.browser.open_tabs.insert(tab);
        ws.browser.active_tab = Some(tab);
        ws
    });
    (guard, handle, view, rx, in_stream)
}

/// What the window asked of the browser that is a way to a page: the commands that would take the block somewhere.
#[cfg(unix)]
fn goings(rx: &mpsc::Receiver<Cmd>) -> Vec<Cmd> {
    rx.try_iter().filter(|cmd| matches!(cmd, Cmd::Navigate { .. } | Cmd::Open { .. } | Cmd::NewTab { .. })).collect()
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_address_bar_of_a_page_has_the_way_to_the_persons_own_browser_and_a_click_hands_over_exactly_that_page(cx: &mut TestAppContext) {
    let (_guard, handle, rx, _peer) = open_page(cx, "https://accounts.example.com/signin?next=%2Fhome");
    let spots = kit::spots(cx, handle, "browser-");
    assert!(spots.contains_key("browser-open-outside"), "the way is in the bar: {:?}", spots.keys().collect::<Vec<_>>());
    let [x, _, w, _] = spots["browser-open-outside"];
    let [bx, _, bw, _] = spots["browser-area-shot"];
    assert!(x >= bx + bw - 1.0, "it stands after the buttons of Inspect and Area, at the end of the bar ({x} after {})", bx + bw);
    assert!(w > 8.0, "it is a button, not a hair ({w})");
    goings(&rx);
    assert_eq!(cx.opened_url(), None, "nothing is opened by the button being drawn");
    kit::click(cx, handle, "browser-", "browser-open-outside");
    assert_eq!(cx.opened_url().as_deref(), Some("https://accounts.example.com/signin?next=%2Fhome"), "the page that the block shows, and nothing else");
    assert!(goings(&rx).is_empty(), "the block itself goes nowhere: the page is handed over, not opened again in the block");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_page_that_is_not_at_a_web_address_has_no_way_out_to_the_system(cx: &mut TestAppContext) {
    for url in ["about:blank", "file:///etc/hosts", "javascript:alert(1)", "https://example.com@elsewhere.example/"] {
        let (_guard, handle, _rx, _peer) = open_page(cx, url);
        let spots = kit::spots(cx, handle, "browser-");
        assert!(spots.contains_key("browser-back"), "the bar is drawn for {url:?}: {:?}", spots.keys().collect::<Vec<_>>());
        assert!(!spots.contains_key("browser-open-outside"), "{url:?} is not handed to the system");
        assert_eq!(cx.opened_url(), None, "{url:?}");
    }
}

/// The browser says something to the window, as its reader does.
#[cfg(unix)]
fn told(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, header: Header) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |ws, cx| ws.browser_event(Event::Header(header), cx))).expect("window open");
}

#[cfg(unix)]
fn card_is_drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> bool {
    kit::spots(cx, handle, "browser-").contains_key("browser-passkey-card")
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_page_that_the_browser_says_asks_for_a_passkey_has_a_card_with_the_way_to_the_persons_browser_that_a_dismissal_takes_away_for_good(cx: &mut TestAppContext) {
    let page = "https://accounts.example.com/signin";
    let (_guard, handle, view, rx, _peer) = open_page_viewed(cx, page);
    assert!(!card_is_drawn(cx, handle), "no card until the browser says that the page asks");
    told(cx, handle, &view, Header::Passkey { url: page.into() });
    let spots = kit::spots(cx, handle, "browser-");
    for name in ["browser-passkey-card", "browser-passkey-open", "browser-passkey-dismiss"] {
        assert!(spots.contains_key(name), "{name} in {:?}", spots.keys().collect::<Vec<_>>());
    }
    let [card_x, card_y, card_w, card_h] = spots["browser-passkey-card"];
    let [open_x, open_y, open_w, open_h] = spots["browser-passkey-open"];
    assert!(open_x >= card_x && open_x + open_w <= card_x + card_w + 0.5, "the button is inside the card: {open_x}+{open_w} in {card_x}+{card_w}");
    assert!(open_y >= card_y && open_y + open_h <= card_y + card_h + 0.5, "and not below it");
    goings(&rx);
    assert_eq!(cx.opened_url(), None, "the card opens nothing by itself");
    kit::click(cx, handle, "browser-", "browser-passkey-open");
    assert_eq!(cx.opened_url().as_deref(), Some(page), "the page that asked, and only that");
    assert!(goings(&rx).is_empty(), "the block itself goes nowhere");
    assert!(card_is_drawn(cx, handle), "opening it elsewhere does not close the card");
    // Dismissed, it goes, and the same page is not offered again.
    kit::click(cx, handle, "browser-", "browser-passkey-dismiss");
    assert!(!card_is_drawn(cx, handle));
    told(cx, handle, &view, Header::Passkey { url: page.into() });
    assert!(!card_is_drawn(cx, handle), "a page whose card was dismissed is not offered it again");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_card_is_for_the_page_that_asked_and_goes_when_another_page_is_shown_and_comes_back_with_its_page(cx: &mut TestAppContext) {
    let page = "https://accounts.example.com/signin";
    let (_guard, handle, view, _rx, _peer) = open_page_viewed(cx, page);
    told(cx, handle, &view, Header::Passkey { url: page.into() });
    assert!(card_is_drawn(cx, handle));
    told(cx, handle, &view, Header::State { tab: 1, url: "https://example.com/other".into(), title: "Other".into(), loading: false });
    assert!(!card_is_drawn(cx, handle), "another page is shown");
    told(cx, handle, &view, Header::State { tab: 1, url: page.into(), title: "Sign in".into(), loading: false });
    assert!(card_is_drawn(cx, handle), "the page that asked is back");
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_offer_for_what_is_not_a_web_address_is_no_card(cx: &mut TestAppContext) {
    for url in ["file:///etc/hosts", "about:blank", "javascript:alert(1)", "https://example.com@elsewhere.example/", ""] {
        let (_guard, handle, view, _rx, _peer) = open_page_viewed(cx, url);
        told(cx, handle, &view, Header::Passkey { url: url.into() });
        assert!(!card_is_drawn(cx, handle), "{url:?}");
    }
}
