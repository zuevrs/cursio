//! The head of a Browser pane is the pane head of a Thread (b2357; his A979j, «текущая выглядит чужеродно хотя это по сути как некий тред», ticked in A994): one row of the same
//! height on the same grid, the address with no frame of its own until the keyboard is in it, the page's tools and the buttons of every pane (split, `...`, close) drawn with the
//! pointer on the head and not while it is somewhere else, and the page under it as plain as the empty room of a Thread (two quiet lines in the middle, no picture over them). At rest
//! the first row is the tile and the address and nothing more; with the pointer the three arrows come in at the left of the address, which does NOT move (his A1020, A1021a, the form's
//! way B and, since his A1039b, «адрес не должен прыгать»: it stands in the middle of the head at one x at rest and under the pointer, `head_steady_tests`), and a strip of tabs is drawn
//! only where there is more than one tab or the chip that goes to the agent's browser. The windows are GPUI's test platform with a
//! stand-in pane (a closed session, nothing is spawned), and the browser is said to be at rest and never started: nothing here looks for the person's browser or starts one. The
//! person's own pages are a stand-in host that does nothing (`Quiet`).
use super::*;
use crate::browser::native::model::TabId;
use crate::browser::native::{Go, Host};
use crate::config::BrowserView;
use crate::palette::Command;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit as kit;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Bounds, ElementId, InputEvent as _, Pixels, TestAppContext};
use std::collections::BTreeMap;
use std::sync::Arc;

pub(super) type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// The pane of the shell that the window has before the Browser is opened.
pub(super) const SHELL: PaneId = 7800;

/// The buttons that every pane's head has and that a Thread's head draws with the pointer on it.
pub(super) const BUTTONS: [&str; 4] = ["pane-move", "pane-close", "pane-split-right", "pane-split-down"];

/// A window 1200 points wide with one tab, a shell in it.
pub(super) fn with_a_shell(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, ws) = kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[SHELL], "shell", window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1200.0), gpui_kit::px(700.0)));
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    (guard, handle, ws)
}

/// Two frames are drawn, as the window draws them between a press and the next key.
pub(super) fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// A Browser pane alone in a tab of its own, in front, with the keyboard, and the browser at rest: the page says `Open a page`. The browser is first said to be being reached, so
/// that opening the tab does not look for the person's own browser or start one, and then to be at rest, which only changes what the page says.
pub(super) fn idle_browser(cx: &mut TestAppContext) -> (Scene, PaneId) {
    let (guard, handle, ws) = with_a_shell(cx);
    cx.update(|cx| ws.update(cx, |ws, _| ws.browser_being_reached()));
    handle
        .update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.run_command(Command::NewBrowserTab, window, cx)))
        .expect("the window is open");
    cx.run_until_parked();
    crate::workspace::float_window_tests::settle(cx, handle);
    let pane = cx.update(|cx| ws.read(cx).front_pane_for_test().expect("a pane in front"));
    assert!(cx.update(|cx| ws.read(cx).is_browser_pane(pane)), "the pane in front is the Browser");
    cx.update(|cx| {
        ws.update(cx, |ws, cx| {
            ws.browser.conn = Conn::Idle;
            cx.notify();
        })
    });
    frames(cx, handle);
    ((guard, handle, ws), pane)
}

/// The pointer is at this point of the window, as a hand puts it, and the frames after it are drawn (what a head draws is decided by where the pointer is).
pub(super) fn point_at(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let _ = window.dispatch_event(
            gpui_kit::MouseMoveEvent { position: gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y)), pressed_button: None, modifiers: Default::default() }.to_platform_input(),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    frames(cx, handle);
}

/// What GPUI says of the picture of a button of a pane's head: `Some(drawn)`, or none where the button has no group to wait for.
pub(super) fn picture(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &'static str, pane: PaneId) -> Option<bool> {
    let id = ElementId::NamedChild(Arc::new(ElementId::from((name, pane))), "picture".into());
    cx.update_window(handle, |_, window, _| window.try_find(id).map(|part| part.visible())).expect("the window is open")
}

/// Whether GPUI draws a part of a head that has an id of its own: not clear, not hidden, and with a box (`pane_view::seen`).
pub(super) fn drawn_part(cx: &mut TestAppContext, handle: AnyWindowHandle, id: (&'static str, PaneId)) -> bool {
    cx.update_window(handle, |_, window, _| window.try_find(id).map(|part| part.visible()))
        .expect("the window is open")
        .unwrap_or_else(|| panic!("{id:?} is not in the window"))
}

/// Whether the last frame painted a solid fill of the place and the size of `area` (`[x, y, w, h]`, in points): the well that a field is typed in. The platform draws no picture, so
/// this is what the window was given to draw.
pub(super) fn a_well_is_painted(cx: &mut TestAppContext, handle: AnyWindowHandle, area: [f32; 4]) -> bool {
    cx.update_window(handle, |_, window, _| {
        let scale = window.scale_factor();
        window.painted_quads().iter().any(|quad| {
            let (x, y) = (quad.bounds.origin.x.0 / scale, quad.bounds.origin.y.0 / scale);
            let (w, h) = (quad.bounds.size.width.0 / scale, quad.bounds.size.height.0 / scale);
            quad.background.as_solid().is_some() && (x - area[0]).abs() <= 1.0 && (y - area[1]).abs() <= 1.0 && (w - area[2]).abs() <= 1.0 && (h - area[3]).abs() <= 1.0
        })
    })
    .expect("the window is open")
}

/// The three arrows of the bar, in their order: back, forward, and reload (or stop while a page loads).
pub(super) const ARROWS: [&str; 3] = ["browser-back", "browser-forward", "browser-reload"];

/// What the window sends to the browser, and the other end of the socket that the sending thread would write to.
pub(super) type Peer = (mpsc::Receiver<Cmd>, crate::os_socket::Stream);

/// The person's own pages in a window that cannot make a system view: a host that does nothing and holds nothing.
pub(super) struct Quiet;

impl Host for Quiet {
    fn place(&self, _window: &mut Window, _bounds: Option<Bounds<Pixels>>) {}
    fn open(&self, _tab: TabId, _url: &str) -> Result<(), String> {
        Ok(())
    }
    fn select(&self, _tab: TabId) {}
    fn close(&self, _tab: TabId) {}
    fn go(&self, _tab: TabId, _to: Go) {}
    fn zoom(&self, _tab: TabId, _zoom: f64) {}
    fn find(&self, _tab: TabId, _text: &str, _backwards: bool) {}
    fn script(&self, _tab: TabId, _source: &str) {}
    fn inspect(&self, _tab: TabId) -> bool {
        false
    }
    fn focus(&self, _on: bool) {}
    fn has_focus(&self) -> bool {
        false
    }
    fn clear_data(&self) {}
}

/// A Browser pane in front whose pages are the person's own (`Quiet` is their host): one tab, at `https://example.com/`, and the agent's browser not there.
pub(super) fn native_browser(cx: &mut TestAppContext) -> (Scene, PaneId) {
    native_browser_with(cx, Rc::new(Quiet))
}

/// `native_browser` with a host of the test's own (one that notes what the window asks of the page, for example).
pub(super) fn native_browser_with(cx: &mut TestAppContext, host: Rc<dyn Host>) -> (Scene, PaneId) {
    let (guard, handle, ws) = kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.browser_view = Some(BrowserView::Native);
        tab_of(&mut ws, &[SHELL], "shell", window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1200.0), gpui_kit::px(700.0)));
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    cx.update(|cx| ws.update(cx, |ws, _| ws.browser_being_reached()));
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.run_command(Command::NewBrowserTab, window, cx))).expect("the window is open");
    cx.run_until_parked();
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_stand_in(host, window, cx))).expect("the window is open");
    crate::workspace::float_window_tests::settle(cx, handle);
    assert!(cx.update(|cx| ws.read(cx).native_person()), "the pages are the stand-in's");
    // A blank tab has the keyboard in its address, as it does for a person who opened one, and the arrows stay drawn while it has: the keyboard goes to the page, as it does when an address is sent.
    cx.update_window(handle, |_, window, cx| {
        ws.update(cx, |ws, cx| {
            let focus = ws.browser.focus.clone();
            window.focus(&focus, cx);
        })
    })
    .expect("the window is open");
    frames(cx, handle);
    assert!(!cx.update_window(handle, |_, window, cx| ws.read(cx).browser_address_has_keyboard(window, cx)).expect("the window is open"), "the keyboard is the page's, not the address's");
    // MENDED to the new fact: the arrows fade out over 120 ms once nothing keeps them (`head_fade_tests`), where they were gone in the frame that the keyboard left the address; the clock runs on past
    // the fade so that the scene begins at rest, as a window does for a person who has not touched the head since.
    crate::widgets::advance_clock(std::time::Duration::from_millis(300));
    let pane = cx.update(|cx| ws.read(cx).front_pane_for_test().expect("a pane in front"));
    frames(cx, handle);
    ((guard, handle, ws), pane)
}

/// `idle_browser`, with the browser live and these tabs (title, address), the first of them the page: what the window sends comes out of the receiver.
pub(super) fn live_browser(cx: &mut TestAppContext, tabs: &[(&str, &str)]) -> (Scene, PaneId, Peer) {
    let ((guard, handle, ws), pane) = idle_browser(cx);
    let (out_stream, in_stream) = crate::os_socket::Stream::pair().expect("a socket pair");
    let _ = in_stream.set_nonblocking(true);
    let (tx, rx) = mpsc::channel();
    let tabs: Vec<TabInfo> = tabs.iter().enumerate().map(|(i, (title, url))| TabInfo { n: i + 1, title: title.to_string(), url: url.to_string(), current: i == 0 }).collect();
    cx.update(|cx| {
        ws.update(cx, |ws, cx| {
            ws.browser.conn = Conn::Live(Live { link: Arc::new(Link::new(out_stream)), out: tx, queued: Arc::new(Mutex::new(VecDeque::new())), _reading: Task::ready(()) });
            if let Some(first) = tabs.first() {
                ws.browser.at = At { tab: first.n, url: first.url.clone(), title: first.title.clone(), loading: false };
            }
            ws.browser.tabs = tabs;
            cx.notify();
        })
    });
    frames(cx, handle);
    ((guard, handle, ws), pane, (rx, in_stream))
}

/// The head of `pane` as the last frame drew it: `[x, y, w, h]`.
pub(super) fn head_of(cx: &mut TestAppContext, handle: AnyWindowHandle, pane: PaneId) -> [f32; 4] {
    kit::spots(cx, handle, "pane-head-")[&format!("pane-head-{pane}")]
}

/// The tile of the head of `pane`, where its name stands.
pub(super) fn tile_of(cx: &mut TestAppContext, handle: AnyWindowHandle, pane: PaneId) -> [f32; 4] {
    kit::spots(cx, handle, "pane-head-tile-")[&format!("pane-head-tile-{pane}")]
}

/// A place on the head, where the pointer comes onto it, and a place in the body of the pane well under it, where it is not.
pub(super) fn on_and_away(head: [f32; 4]) -> ((f32, f32), (f32, f32)) {
    let middle = head[0] + head[2] / 2.0;
    ((middle, head[1] + head[3] / 2.0), (middle, head[1] + head[3] + 150.0))
}

/// The pointer comes to this place and the clock runs on past what eases in with it, as it does for a hand.
pub(super) fn pointer_on(cx: &mut TestAppContext, handle: AnyWindowHandle, at: (f32, f32)) {
    point_at(cx, handle, at);
    crate::widgets::advance_clock(std::time::Duration::from_millis(300));
    frames(cx, handle);
}

/// Whether two numbers of a layout are the same place, to half a point.
pub(super) fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= 0.5
}

/// Whether two boxes of a layout (`[x, y, w, h]`) are the same, each number to half a point.
pub(super) fn same(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter().zip(b.iter()).all(|(a, b)| near(*a, *b))
}

/// The pointer moves to this place and nothing else is done: the move is handled, and what it set going is let go of when its update ends. No frame is drawn.
pub(super) fn move_to(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let _ = window.dispatch_event(
            gpui_kit::MouseMoveEvent { position: gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y)), pressed_button: None, modifiers: Default::default() }.to_platform_input(),
            cx,
        );
    })
    .expect("the window is open");
}

/// What the probes with this prefix say after ONE frame (`kit::spots` draws two): what an earlier frame drew is forgotten first, so a part is in the answer only if this frame drew it.
pub(super) fn one_frame(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str) -> BTreeMap<String, [f32; 4]> {
    cx.update_window(handle, |_, window, cx| {
        crate::probe::forget_named(prefix);
        window.render_frame(cx);
        crate::probe::all()
            .lines()
            .filter_map(|line| {
                let (name, rest) = line.split_once(": ")?;
                if !name.starts_with(prefix) {
                    return None;
                }
                let at: Vec<f32> = rest.split_whitespace().filter_map(|number| number.parse().ok()).collect();
                Some((name.to_string(), <[f32; 4]>::try_from(at).ok()?))
            })
            .collect()
    })
    .expect("the window is open")
}

/// What GPUI says of the picture of a button of a head that has no pane in its id (`browser-newtab`): `Some(drawn)`, or none where the button has no group to wait for.
pub(super) fn picture_named(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &'static str) -> Option<bool> {
    let id = ElementId::NamedChild(Arc::new(ElementId::from(name)), "picture".into());
    cx.update_window(handle, |_, window, _| window.try_find(id).map(|part| part.visible())).expect("the window is open")
}

/// The chips that a strip drew, by the number in their names (`browser-tab-1`: its name `browser-tab-name-1` and its close `browser-tab-close-1` are parts of a chip, not chips).
pub(super) fn chips_of(spots: &BTreeMap<String, [f32; 4]>, prefix: &str) -> Vec<String> {
    spots.keys().filter(|name| name.strip_prefix(prefix).is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()))).cloned().collect()
}

/// What a head of either kind of pane draws of the arrows, in the three states that matter. NEW FACT (his A1039b, «адрес не должен прыгать»): the arrows no longer push the address.
/// At rest they have no box at all; with the pointer on the head they stand at the LEFT of the address, a small gap before it, the first not over the tile; the address stands where
/// it stood at rest (the same box), and when the pointer goes they are gone again, with no hole, and the address is still where it was.
fn the_arrows_come_and_go_with_the_pointer(cx: &mut TestAppContext, handle: AnyWindowHandle, pane: PaneId) {
    let (on, away) = on_and_away(head_of(cx, handle, pane));
    let (gap, between) = (design::pane_head().gap, design::rhythm::BETWEEN_BUTTONS);
    point_at(cx, handle, away);
    let rest = kit::spots(cx, handle, "browser-");
    for name in ARROWS {
        assert!(!rest.contains_key(name), "{name} is not drawn at rest, and not clear either (a part that is only clear keeps its room and leaves a hole): {:?}", rest.keys().collect::<Vec<_>>());
    }
    let (tile, url_rest) = (tile_of(cx, handle, pane), rest["browser-url"]);
    assert!(url_rest[0] >= tile[0] + tile[2] + gap - 0.5, "at rest the address stands at least one gap of the head's grid from the tile: tile {tile:?}, address {url_rest:?}, the gap is {gap}");

    pointer_on(cx, handle, on);
    let pointed = kit::spots(cx, handle, "browser-");
    let [back, forward, reload] = ARROWS.map(|name| *pointed.get(name).unwrap_or_else(|| panic!("{name} is drawn with the pointer on the head: {:?}", pointed.keys().collect::<Vec<_>>())));
    let url = pointed["browser-url"];
    assert!(same(url, url_rest), "the address is where it stood at rest: the arrows come in beside it and do not push it: {url_rest:?} then {url:?}");
    assert!(back[0] >= tile[0] + tile[2] + gap - 0.5, "the first arrow does not stand over the tile: tile {tile:?}, back {back:?}");
    assert!(near(forward[0] - (back[0] + back[2]), between), "forward stands one small gap from back: {back:?} {forward:?}");
    assert!(near(reload[0] - (forward[0] + forward[2]), between), "reload stands one small gap from forward: {forward:?} {reload:?}");
    assert!(near(url[0] - (reload[0] + reload[2]), between), "the address stands to the right of the three, a small gap after them: {reload:?} {url:?}");

    point_at(cx, handle, away);
    // MENDED to the new fact: the arrows fade out over 120 ms (`head_fade_tests`), so they are read gone once the clock has run past it; the address stands where it was while they go too.
    assert!(same(kit::spots(cx, handle, "browser-")["browser-url"], url_rest), "the address is where it was while the arrows go out: {url_rest:?}");
    crate::widgets::advance_clock(std::time::Duration::from_millis(300));
    frames(cx, handle);
    let gone = kit::spots(cx, handle, "browser-");
    for name in ARROWS {
        assert!(!gone.contains_key(name), "{name} goes with the pointer, and is not left as a hole");
    }
    assert!(same(gone["browser-url"], url_rest), "the address is where it was: {url_rest:?} then {:?}", gone["browser-url"]);
}

#[gpui_kit::test]
fn the_tools_and_the_buttons_of_every_pane_come_with_the_pointer_on_the_head_as_those_of_a_thread_do(cx: &mut TestAppContext) {
    let ((_guard, handle, _ws), pane) = idle_browser(cx);
    let head = kit::spots(cx, handle, "pane-head-")[&format!("pane-head-{pane}")];
    let (on, away) = ((head[0] + head[2] / 2.0, head[1] + head[3] / 2.0), (head[0] + head[2] / 2.0, head[1] + head[3] + 150.0));
    // The pointer is in the body of the pane, well under the head: the split buttons, the `...` and Close are there, and not drawn, as they are in the head of a Thread.
    point_at(cx, handle, away);
    for name in BUTTONS {
        assert_eq!(picture(cx, handle, name, pane), Some(false), "{name} waits for the pointer");
    }
    assert!(!drawn_part(cx, handle, ("browser-tools", pane)), "so do the tools that read the page for an agent, which stand in one box that comes and goes with the head");
    // MENDED to the new fact (the head at rest, row 7 of `pack_heads_cards_and_overlays_1201`; rule 8): the tile that the pane is picked up by waits for the pointer too, as a Thread's does; it was
    // drawn at rest. The part is clear and not gone, so the place to pick the pane up by is where the pointer finds it (`tile_tests`).
    assert!(!drawn_part(cx, handle, ("pane-drag", pane)), "the tile that the pane is picked up by waits for the pointer, and the head at rest is the address");
    // The pointer comes onto the head: all of it is drawn, and nothing stands elsewhere. NEW FACT (his A1039b): the address does not move at all (it used to give the three arrows its
    // left part and keep only its right edge); the arrows come in beside it (`head_steady_tests`).
    let at_rest = kit::spots(cx, handle, "browser-");
    point_at(cx, handle, on);
    assert!(drawn_part(cx, handle, ("pane-drag", pane)), "the pointer on the head brings the tile");
    for name in BUTTONS {
        assert_eq!(picture(cx, handle, name, pane), Some(true), "{name} is drawn with the pointer on the head");
    }
    assert!(drawn_part(cx, handle, ("browser-tools", pane)), "and the tools");
    let pointed = kit::spots(cx, handle, "browser-");
    assert_eq!(at_rest.get("browser-annotate"), pointed.get("browser-annotate"), "the tools stand where they stood");
    let (rest_url, url) = (at_rest["browser-url"], pointed["browser-url"]);
    assert!(same(rest_url, url), "the address stands where it stood: {rest_url:?} and {url:?}");
    // A pointer that goes away takes them with it again.
    point_at(cx, handle, away);
    assert_eq!(picture(cx, handle, "pane-close", pane), Some(false));
}

#[gpui_kit::test]
fn the_buttons_of_the_page_wear_the_quiet_ink_of_the_frame_and_stand_on_the_grid_of_a_head(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), pane) = idle_browser(cx);
    // NEW FACT (his A1020): the three are in the head only with the pointer on it, so the pointer comes first; at rest they are not drawn and say nothing of their ink.
    let (on, _) = on_and_away(head_of(cx, handle, pane));
    pointer_on(cx, handle, on);
    controls::forget_pictures();
    frames(cx, handle);
    let (told, theme) = (controls::pictures_drawn(), cx.update(|cx| ws.read(cx).theme));
    for name in ["browser-back", "browser-forward", "browser-reload"] {
        assert_eq!(told.get(name).copied(), Some((theme.chrome_rest, Some(theme.text_dim))), "{name} wears the ink that the buttons of a head wear at rest: {:?}", told.keys().collect::<Vec<_>>());
    }
    // MENDED to the new fact (his A1039b, «адрес не должен прыгать»): the first arrow no longer stands one gap of the head's grid from the tile. The address is fixed in the middle of the head
    // and the arrows are laid at ITS left, a small gap before it, wherever that is (`head_steady_tests` says where, at four widths); so what stands here is that they are on the head's own
    // grid after the tile (not over it, and one head's gap from it at least) and that they end where the address begins, or lie over its left end where the head has no room beside it.
    let tile = kit::spots(cx, handle, "pane-head-tile-")[&format!("pane-head-tile-{pane}")];
    let [back, reload, url] = ["browser-back", "browser-reload", "browser-url"].map(|name| kit::spots(cx, handle, name)[name]);
    let wanted = design::pane_head().gap;
    assert!(back[0] - (tile[0] + tile[2]) >= wanted - 0.5, "the first arrow is a head's gap from the tile at least: tile {tile:?}, arrow {back:?}, the head's gap is {wanted}");
    let beside = (url[0] - (reload[0] + reload[2]) - design::rhythm::BETWEEN_BUTTONS).abs() <= 0.5;
    let over = (back[0] - url[0]).abs() <= 0.5;
    assert!(beside || over, "the arrows end a small gap before the address or lie over its left end: {back:?} {reload:?} {url:?}");
}

#[gpui_kit::test]
fn the_address_takes_the_keyed_frame_while_the_keyboard_is_in_it(cx: &mut TestAppContext) {
    // b4646 (the judge's row 2): the claim of this test that the address has NO well at rest is DELETED, because the address is drawn as the field it is (`FieldState::Rest`); it was a pin of look.
    let ((_guard, handle, ws), _pane) = idle_browser(cx);
    kit::click(cx, handle, "browser-", "browser-url");
    frames(cx, handle);
    assert!(cx.update_window(handle, |_, window, cx| ws.read(cx).browser_address_has_keyboard(window, cx)).expect("the window is open"), "the keyboard is in the address");
    // NEW FACT (his A1020): the three arrows stay while the address is typed in, so the field stands to the right of them and its box is read again, where it stands now.
    let url = kit::spots(cx, handle, "browser-url")["browser-url"];
    assert!(a_well_is_painted(cx, handle, url), "and the field takes its frame while it has the keyboard");
}

#[gpui_kit::test]
fn the_page_that_waits_for_an_address_says_its_two_lines_in_the_middle_with_no_picture_over_them(cx: &mut TestAppContext) {
    let ((_guard, handle, _ws), _pane) = idle_browser(cx);
    let said = kit::spots(cx, handle, "state-browser-idle");
    let (block, title, hint) = (said["state-browser-idle"], said["state-browser-idle-title"], said["state-browser-idle-hint"]);
    let (words, page) = ((title[1] + hint[1] + hint[3]) / 2.0, block[1] + block[3] / 2.0);
    assert!((words - page).abs() <= 2.0, "the two lines stand in the middle of the page as the words of a Thread's empty room do: their middle is {words}, the page's is {page}");
}

/// The split buttons of the head are the person's to hide, as those of a Thread's and a Terminal's head are (his A1013a, «надо тоже они настраивались также как и для тредов и
/// терминалов»): a list of hidden pane buttons that names `pane-split-right` takes that one out of the head and leaves `pane-split-down`, `...` and Close.
#[gpui_kit::test]
fn a_split_button_that_the_person_hid_is_not_drawn_in_the_head_of_the_browser_as_in_a_thread(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), pane) = idle_browser(cx);
    let head = kit::spots(cx, handle, "pane-head-")[&format!("pane-head-{pane}")];
    let on = (head[0] + head[2] / 2.0, head[1] + head[3] / 2.0);
    point_at(cx, handle, on);
    for name in ["pane-split-right", "pane-split-down"] {
        assert_eq!(picture(cx, handle, name, pane), Some(true), "{name} is drawn with the pointer on the head while the file hides nothing");
    }
    cx.update(|cx| {
        ws.update(cx, |ws, cx| {
            ws.config.pane_buttons_hidden = Some(vec!["pane-split-right".to_string()]);
            cx.notify();
        })
    });
    point_at(cx, handle, on);
    assert_eq!(picture(cx, handle, "pane-split-right", pane), None, "Split right is hidden, so it is not in the head at all");
    for name in ["pane-split-down", "pane-move", "pane-close"] {
        assert_eq!(picture(cx, handle, name, pane), Some(true), "{name} is not on the list and stays");
    }
}

/// NEW FACT (his A1039b): the address no longer stands one gap from the tile; it is fixed in the middle of the head (`head_steady_tests` reads it at four widths), and at rest it is
/// never nearer to the tile than one gap of the grid.
#[gpui_kit::test]
fn at_rest_the_first_row_of_the_head_is_the_tile_and_the_address_in_the_middle_and_the_three_arrows_have_no_box(cx: &mut TestAppContext) {
    let ((_guard, handle, _ws), pane) = idle_browser(cx);
    let (_, away) = on_and_away(head_of(cx, handle, pane));
    point_at(cx, handle, away);
    let spots = kit::spots(cx, handle, "browser-");
    for name in ARROWS {
        assert!(!spots.contains_key(name), "{name} is not drawn at rest, and not clear either (a part that is only clear keeps its room and leaves a hole): {:?}", spots.keys().collect::<Vec<_>>());
    }
    let (tile, url, head) = (tile_of(cx, handle, pane), spots["browser-url"], head_of(cx, handle, pane));
    let wanted = design::pane_head().gap;
    assert!(url[0] >= tile[0] + tile[2] + wanted - 0.5, "the address is not nearer to the tile than the head's gap: tile {tile:?}, address {url:?}, the gap is {wanted}");
    assert!(near(url[0] + url[2] / 2.0, head[0] + head[2] / 2.0), "and it stands in the middle of the head: head {head:?}, address {url:?}");
}

#[gpui_kit::test]
fn with_the_pointer_on_the_head_the_three_arrows_come_in_at_the_left_of_the_address_and_it_stays_where_it_was(cx: &mut TestAppContext) {
    let ((_guard, handle, _ws), pane) = idle_browser(cx);
    the_arrows_come_and_go_with_the_pointer(cx, handle, pane);
}

/// NEW FACT (his A1039b, «адрес не должен прыгать»): the address does not jump between two places any more, it has one. After the pointer's move, in each of the frames that follow, the
/// address is at that place, and the arrows are drawn from the frame after the pointer came until the fade that follows its leaving is over (`head_fade_tests` reads how clear they are at each
/// moment of it): within two frames of the move, and, since they fade out over 120 ms, still in the frames right after the pointer left and out one frame after the clock has run past the
/// fade. The frames are read one at a time (`one_frame`), at the instants that the test gives them: the clock is pinned, so a frame is of the instant of the one before it.
#[gpui_kit::test]
fn the_arrows_fade_in_and_out_with_the_pointer_and_the_address_is_at_one_place_in_every_frame(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let ((_guard, handle, _ws), pane) = idle_browser(cx);
    let (on, away) = on_and_away(head_of(cx, handle, pane));
    point_at(cx, handle, away);
    let rest = one_frame(cx, handle, "browser-")["browser-url"];
    let watch = |cx: &mut TestAppContext, to: (f32, f32)| -> Vec<(bool, [f32; 4])> {
        move_to(cx, handle, to);
        (0..3)
            .map(|_| {
                let spots = one_frame(cx, handle, "browser-");
                (ARROWS.iter().all(|name| spots.contains_key(*name)), spots["browser-url"])
            })
            .collect()
    };
    let coming = watch(cx, on);
    eprintln!("after the pointer comes onto the head, frame by frame (the three arrows are drawn, the address's box): {coming:?}, at rest {rest:?}");
    for (_, url) in &coming {
        assert!(same(*url, rest), "the address is at its one place in every frame: {url:?} against {rest:?}: {coming:?}");
    }
    assert!(coming[1].0 && coming[2].0, "the arrows are in within two frames of the move and stay: {coming:?}");
    // Time goes by with the pointer on the head, and the arrows are whole when it leaves (a fade that has not begun to show anything has nothing to fade out).
    crate::widgets::advance_clock(std::time::Duration::from_millis(300));
    one_frame(cx, handle, "browser-");
    let going = watch(cx, away);
    eprintln!("after the pointer leaves the head, frame by frame: {going:?}");
    for (_, url) in &going {
        assert!(same(*url, rest), "the address is at its one place in every frame: {url:?} against {rest:?}: {going:?}");
    }
    // MENDED to the new fact: they were out within two frames of the pointer's leaving; they fade out over 120 ms now, so they are still drawn in those frames (the clock stands) and gone once it has run.
    assert!(going.iter().all(|(drawn, _)| *drawn), "the arrows are still there, on their way out, in the frames right after the pointer's leaving: {going:?}");
    crate::widgets::advance_clock(std::time::Duration::from_millis(300));
    let after = one_frame(cx, handle, "browser-");
    assert!(!ARROWS.iter().any(|name| after.contains_key(*name)), "the arrows are out once the fade is over: {:?}", after.keys().collect::<Vec<_>>());
    assert!(same(after["browser-url"], rest), "and the address is at its one place: {rest:?} then {:?}", after["browser-url"]);
}

#[gpui_kit::test]
fn while_the_address_is_typed_in_the_three_arrows_stay_drawn_when_the_pointer_goes(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), pane) = idle_browser(cx);
    let (on, away) = on_and_away(head_of(cx, handle, pane));
    pointer_on(cx, handle, on);
    kit::click(cx, handle, "browser-", "browser-url");
    frames(cx, handle);
    assert!(cx.update_window(handle, |_, window, cx| ws.read(cx).browser_address_has_keyboard(window, cx)).expect("the window is open"), "the keyboard is in the address");
    let typed = kit::spots(cx, handle, "browser-");
    point_at(cx, handle, away);
    let after = kit::spots(cx, handle, "browser-");
    for name in ARROWS {
        assert!(after.contains_key(name), "{name} stays while the address has the keyboard, with the pointer gone: {:?}", after.keys().collect::<Vec<_>>());
    }
    assert_eq!(after["browser-url"], typed["browser-url"], "and the field that is typed in does not move when the pointer goes");
    // The keyboard goes back to the page: nothing keeps them, and they go with the pointer that is not there.
    cx.update_window(handle, |_, window, cx| {
        ws.update(cx, |ws, cx| {
            let focus = ws.browser.focus.clone();
            window.focus(&focus, cx);
        })
    })
    .expect("the window is open");
    frames(cx, handle);
    // MENDED to the new fact: they fade out over 120 ms once nothing keeps them (`head_fade_tests`), so they are read gone after the clock has run past it.
    crate::widgets::advance_clock(std::time::Duration::from_millis(300));
    frames(cx, handle);
    let left = kit::spots(cx, handle, "browser-");
    for name in ARROWS {
        assert!(!left.contains_key(name), "{name} goes once the address does not have the keyboard and the pointer is not on the head");
    }
}

#[gpui_kit::test]
fn while_a_menu_of_the_head_is_open_the_three_arrows_stay_drawn_when_the_pointer_goes(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), pane) = idle_browser(cx);
    let (on, away) = on_and_away(head_of(cx, handle, pane));
    pointer_on(cx, handle, on);
    handle
        .update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.open_head_menu(pane, gpui_kit::point(gpui_kit::px(on.0), gpui_kit::px(on.1)), window, cx)))
        .expect("the window is open");
    cx.run_until_parked();
    point_at(cx, handle, away);
    let open = kit::spots(cx, handle, "browser-");
    for name in ARROWS {
        assert!(open.contains_key(name), "{name} stays while a menu of the head is open, with the pointer gone: {:?}", open.keys().collect::<Vec<_>>());
    }
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.close_pane_menu(window, cx))).expect("the window is open");
    point_at(cx, handle, away);
    // MENDED to the new fact: they fade out over 120 ms once nothing keeps them (`head_fade_tests`), so they are read gone after the clock has run past it.
    crate::widgets::advance_clock(std::time::Duration::from_millis(300));
    frames(cx, handle);
    let closed = kit::spots(cx, handle, "browser-");
    for name in ARROWS {
        assert!(!closed.contains_key(name), "{name} goes once the menu is closed and the pointer is not on the head");
    }
}

#[gpui_kit::test]
fn the_arrows_of_the_persons_own_pages_come_and_go_with_the_pointer_as_those_of_the_agents_browser_do(cx: &mut TestAppContext) {
    let ((_guard, handle, _ws), pane) = native_browser(cx);
    the_arrows_come_and_go_with_the_pointer(cx, handle, pane);
}

#[test]
fn a_strip_of_tabs_is_wanted_for_more_than_one_tab_or_for_the_chip_of_the_agents_browser() {
    assert!(!strip_wanted(0, false), "no tab");
    assert!(!strip_wanted(1, false), "one tab says itself in the address");
    assert!(strip_wanted(2, false), "two tabs are chosen among");
    assert!(strip_wanted(1, true), "one tab and the chip that goes to the agent's browser");
    assert!(strip_wanted(0, true), "the chip alone");
}

#[gpui_kit::test]
fn a_strip_of_tabs_is_not_drawn_for_one_tab_of_the_agents_browser_and_its_plus_stands_first_in_the_right_group_of_the_head(cx: &mut TestAppContext) {
    let ((_guard, handle, _ws), pane, (rx, _peer)) = live_browser(cx, &[("Example Domain", "https://example.com/")]);
    let (on, away) = on_and_away(head_of(cx, handle, pane));
    point_at(cx, handle, away);
    let spots = kit::spots(cx, handle, "browser-");
    assert_eq!(chips_of(&spots, "browser-tab-"), Vec::<String>::new(), "no chip for the one tab: {:?}", spots.keys().collect::<Vec<_>>());
    assert!(!spots.keys().any(|name| name.starts_with("browser-tab-name-") || name.starts_with("browser-tab-close-")), "and no name or close of one: {:?}", spots.keys().collect::<Vec<_>>());
    assert_eq!(picture_named(cx, handle, "browser-newtab"), Some(false), "the plus waits for the pointer, as the buttons of the head do");
    pointer_on(cx, handle, on);
    let spots = kit::spots(cx, handle, "browser-");
    let head = head_of(cx, handle, pane);
    let (plus, url) = (spots["browser-newtab"], spots["browser-url"]);
    let annotate = *spots.get("browser-annotate").unwrap_or_else(|| panic!("the tools are in the head: {:?}", spots.keys().collect::<Vec<_>>()));
    assert!(plus[1] >= head[1] - 0.5 && plus[1] + plus[3] <= head[1] + head[3] + 0.5, "the plus is in the head: {plus:?} in {head:?}");
    assert!(plus[0] >= url[0] + url[2] - 0.5, "to the right of the address: {url:?} {plus:?}");
    assert!(plus[0] + plus[2] <= annotate[0] + 0.5, "and in front of the tools, which are the rest of the right group: {plus:?} {annotate:?}");
    assert_eq!(picture_named(cx, handle, "browser-newtab"), Some(true), "it is drawn with the pointer on the head");
    rx.try_iter().for_each(drop);
    kit::click(cx, handle, "browser-", "browser-newtab");
    assert!(rx.try_iter().any(|cmd| cmd == Cmd::NewTab { url: None }), "the plus of the head opens a tab as the plus of the strip did");
}

#[gpui_kit::test]
fn a_strip_of_tabs_is_drawn_for_two_tabs_of_the_agents_browser_with_the_plus_at_its_end(cx: &mut TestAppContext) {
    let ((_guard, handle, _ws), pane, _peer) = live_browser(cx, &[("Example Domain", "https://example.com/"), ("The Rust Language", "https://rust-lang.org/")]);
    let (on, _) = on_and_away(head_of(cx, handle, pane));
    pointer_on(cx, handle, on);
    let spots = kit::spots(cx, handle, "browser-");
    let head = head_of(cx, handle, pane);
    assert_eq!(chips_of(&spots, "browser-tab-"), ["browser-tab-1", "browser-tab-2"], "a chip for each tab: {:?}", spots.keys().collect::<Vec<_>>());
    let (strip_plus, last) = (spots["browser-newtab"], spots["browser-tab-2"]);
    assert!(strip_plus[1] >= head[1] + head[3] - 0.5, "the plus is in the strip under the head, not in the head: {strip_plus:?} under {head:?}");
    assert!(strip_plus[0] >= last[0] + last[2] - 0.5, "after the last chip: {last:?} {strip_plus:?}");
}

#[gpui_kit::test]
fn a_strip_of_tabs_is_not_drawn_for_one_tab_of_the_persons_pages_and_is_with_the_chip_of_the_agents_browser_or_a_second_tab(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), pane) = native_browser(cx);
    let (on, away) = on_and_away(head_of(cx, handle, pane));
    point_at(cx, handle, away);
    let spots = kit::spots(cx, handle, "native-");
    assert_eq!(chips_of(&spots, "native-tab-"), Vec::<String>::new(), "no chip for the one tab: {:?}", spots.keys().collect::<Vec<_>>());
    assert!(!spots.contains_key("native-source-agent"), "and none that goes to the agent's browser, which is not there: {:?}", spots.keys().collect::<Vec<_>>());
    assert_eq!(picture_named(cx, handle, "native-newtab"), Some(false), "the plus waits for the pointer, as the buttons of the head do");
    pointer_on(cx, handle, on);
    let spots = kit::spots(cx, handle, "native-");
    let head = head_of(cx, handle, pane);
    let plus = spots["native-newtab"];
    let (url, annotate) = (kit::spots(cx, handle, "browser-url")["browser-url"], kit::spots(cx, handle, "browser-annotate")["browser-annotate"]);
    assert!(plus[1] >= head[1] - 0.5 && plus[1] + plus[3] <= head[1] + head[3] + 0.5, "the plus is in the head: {plus:?} in {head:?}");
    assert!(plus[0] >= url[0] + url[2] - 0.5 && plus[0] + plus[2] <= annotate[0] + 0.5, "between the address and the tools, in front of the right group: {url:?} {plus:?} {annotate:?}");
    assert_eq!(picture_named(cx, handle, "native-newtab"), Some(true), "it is drawn with the pointer on the head");

    // The agent has a browser that can be looked at: its chip is a thing to reach, so the strip is drawn with the one tab in it, and the plus stands at the end of the strip.
    cx.update(|cx| {
        ws.update(cx, |ws, cx| {
            ws.browser.seen_open = Some(SystemTime::now());
            cx.notify();
        })
    });
    frames(cx, handle);
    let spots = kit::spots(cx, handle, "native-");
    assert_eq!(chips_of(&spots, "native-tab-").len(), 1, "the one tab has its chip: {:?}", spots.keys().collect::<Vec<_>>());
    assert!(spots.contains_key("native-source-agent"), "next to the chip that goes to the agent's browser: {:?}", spots.keys().collect::<Vec<_>>());
    assert!(spots["native-newtab"][1] >= head[1] + head[3] - 0.5, "and the plus is in the strip under the head: {:?} under {head:?}", spots["native-newtab"]);

    // Without that chip, a second tab brings the strip too.
    cx.update(|cx| {
        ws.update(cx, |ws, cx| {
            ws.browser.seen_open = None;
            cx.notify();
        })
    });
    frames(cx, handle);
    assert_eq!(chips_of(&kit::spots(cx, handle, "native-"), "native-tab-"), Vec::<String>::new(), "the chip gone, the one tab has no strip again");
    pointer_on(cx, handle, on);
    kit::click(cx, handle, "native-", "native-newtab");
    frames(cx, handle);
    let spots = kit::spots(cx, handle, "native-");
    assert_eq!(chips_of(&spots, "native-tab-").len(), 2, "a second tab, a chip for each: {:?}", spots.keys().collect::<Vec<_>>());
    assert!(spots["native-newtab"][1] >= head[1] + head[3] - 0.5, "and the plus is at the end of the strip, as it was: {:?}", spots["native-newtab"]);
}

/// The chip of a tab draws the name of its page (`tab_label`: the title, else the address, else `New tab`) at the width of a pane, and not a chip with a hole where the name should be.
/// The agent's browser, two tabs with titles: the long title fills the chip to its widest and is cut there, the short one makes a chip that is only as wide as it needs.
#[gpui_kit::test]
fn the_chip_of_a_tab_of_the_agents_browser_draws_the_name_of_its_page_at_the_width_of_a_pane(cx: &mut TestAppContext) {
    let ((_guard, handle, _ws), _pane, _peer) = live_browser(cx, &[("The Rust Programming Language", "https://rust-lang.org/"), ("Rust", "https://example.com/")]);
    let spots = kit::spots(cx, handle, "browser-tab-");
    let [chip_long, chip_short] = ["browser-tab-1", "browser-tab-2"].map(|name| spots[name]);
    let [name_long, name_short] = ["browser-tab-name-1", "browser-tab-name-2"].map(|name| spots[name]);
    eprintln!("the agent's browser, two tabs: chips {chip_long:?} {chip_short:?}, names {name_long:?} {name_short:?}");
    for (chip, name, what) in [(chip_long, name_long, "the long title"), (chip_short, name_short, "the short title")] {
        assert!(name[2] >= 20.0, "{what} has room to be read: its name is {} points wide in a chip of {}", name[2], chip[2]);
        assert!(name[0] >= chip[0] - 0.5 && name[0] + name[2] <= chip[0] + chip[2] + 0.5, "and stands inside the chip: {name:?} in {chip:?}");
    }
    assert!(chip_short[2] < chip_long[2], "a chip is as wide as its name needs: {chip_short:?} against {chip_long:?}");
}

/// The same for the person's own pages (one window to a test, so a second scene is a test of its own): the chip of the one tab is drawn with the chip that goes to the agent's browser,
/// and its name has room, first as the address (what the chip says while a page has no title) and then as the title when the page says one.
#[gpui_kit::test]
fn the_chip_of_a_tab_of_the_persons_pages_draws_the_name_of_its_page_at_the_width_of_a_pane(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), _pane) = native_browser(cx);
    cx.update(|cx| {
        ws.update(cx, |ws, cx| {
            ws.browser.seen_open = Some(SystemTime::now());
            cx.notify();
        })
    });
    frames(cx, handle);
    let spots = kit::spots(cx, handle, "native-tab-");
    let chips = chips_of(&spots, "native-tab-");
    assert_eq!(chips.len(), 1, "the person's tab has its chip: {:?}", spots.keys().collect::<Vec<_>>());
    let number = chips[0].trim_start_matches("native-tab-").to_string();
    let (chip, name) = (spots[&chips[0]], spots[&format!("native-tab-name-{number}")]);
    eprintln!("the person's pages, one tab with no title and the chip of the agent's browser: chip {chip:?}, name {name:?}");
    assert!(name[2] >= 20.0, "the address, which is the name of a page with no title, has room to be read: {name:?} in {chip:?}");

    // The page says its title, and the chip draws that: inside the chip, with room to be read, and the chip is wider for it (the chips are as wide as their names need, to 140 points).
    let tab: TabId = number.parse().expect("a chip of the person's tabs is numbered by its tab");
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(tab, crate::browser::native::model::Change::Title("The Rust Programming Language".to_string()), cx)));
    frames(cx, handle);
    let spots = kit::spots(cx, handle, "native-tab-");
    let (titled_chip, titled_name) = (spots[&chips[0]], spots[&format!("native-tab-name-{number}")]);
    eprintln!("the person's pages, one tab with a title and the chip of the agent's browser: chip {titled_chip:?}, name {titled_name:?}");
    assert!(titled_name[2] >= 20.0, "the title of the person's tab has room to be read: {titled_name:?} in {titled_chip:?}");
    assert!(
        titled_name[0] >= titled_chip[0] - 0.5 && titled_name[0] + titled_name[2] <= titled_chip[0] + titled_chip[2] + 0.5,
        "and stands inside the chip: {titled_name:?} in {titled_chip:?}"
    );
    assert!(titled_chip[2] > chip[2], "the chip is wider for the longer name: {chip:?} then {titled_chip:?}");
}
