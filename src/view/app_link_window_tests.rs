//! A link that opens another program, in a pane's output (`links::apps`, the setting `app_links`, the sheet of `view/app_link.rs`), in a window of
//! GPUI's test platform: with `Ask first` a ⌘-click on a `vscode://` link opens nothing and puts up the sheet, and `Open` (or Return) opens the address,
//! `Cancel` (or Escape) opens nothing, and `Always open this kind` opens it, keeps the kind as trusted and tells the window so; the next link of that kind
//! opens at once. `Always` opens every kind at once, `Never` leaves the link as text, and `javascript:` is a link under no setting. The web is never
//! asked about.
use super::*;
use crate::links::apps;
use crate::session::Session;
use crate::theme::Appearance;
use crate::testkit::wire::pane_info_for_test;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, InputEvent as _, Modifiers, TestAppContext, point, px};
use std::cell::RefCell;
use std::rc::Rc;

/// A window of one pane that has the keyboard, and what the view said to the window.
struct Pane {
    handle: AnyWindowHandle,
    terminal: Entity<Terminal>,
    view: Entity<TerminalView>,
    seen: Rc<RefCell<Vec<String>>>,
}

impl Pane {
    fn open(cx: &mut TestAppContext, id: u32, setting: crate::config::AppLinks) -> Pane {
        apps::reset();
        let session = Session::connect(false).expect("a server inside the test");
        session.close();
        let theme = Theme::new(Appearance::Dark);
        let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &pane_info_for_test(id), theme.term, cx)));
        session.unregister(id);
        let (handle, view) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| TerminalView::new(terminal.clone(), theme, px(13.0), window, cx))
            })
            .expect("a window")
        });
        let seen = Rc::new(RefCell::new(Vec::new()));
        let told = seen.clone();
        cx.update(|cx| {
            cx.subscribe(&view, move |_, event: &TerminalViewEvent, _| {
                let said = match event {
                    TerminalViewEvent::LinkTrusted => Some("trusted".to_string()),
                    TerminalViewEvent::OpenFile { path, .. } => Some(format!("open file {}", path.display())),
                    TerminalViewEvent::OpenWebLink(url) => Some(format!("open web {url}")),
                    TerminalViewEvent::Typed => Some("typed".to_string()),
                    _ => None,
                };
                if let Some(said) = said {
                    told.borrow_mut().push(said);
                }
            })
            .detach();
        });
        let pane = Pane { handle, terminal, view, seen };
        cx.update(|cx| {
            pane.view.update(cx, |view, _| view.app_links = setting);
        });
        let focus = cx.update(|cx| pane.view.read(cx).focus.clone());
        cx.update_window(pane.handle, |_, window, cx| window.focus(&focus, cx)).expect("the window is open");
        pane
    }

    /// The setting `app_links` as the window gives it to a pane.
    fn set(&self, cx: &mut TestAppContext, setting: crate::config::AppLinks) {
        cx.update(|cx| self.view.update(cx, |view, _| view.app_links = setting));
    }

    /// The setting `web_links` as the window gives it to a pane.
    fn set_web(&self, cx: &mut TestAppContext, setting: crate::config::WebLinks) {
        cx.update(|cx| self.view.update(cx, |view, _| view.web_links = setting));
    }

    /// What a program prints, as the screen takes it, on a screen that was cleared first.
    fn show(&self, cx: &mut TestAppContext, text: &str) {
        cx.update(|cx| {
            self.terminal.update(cx, |terminal, _| {
                let mut screen = terminal.term.lock();
                let mut parser = Processor::<StdSyncHandler>::new();
                parser.advance(&mut *screen, b"\x1b[2J\x1b[H");
                parser.advance(&mut *screen, text.as_bytes());
            })
        });
        self.draw(cx);
    }

    /// Two frames are drawn, so that what the first one laid out is where the second finds it.
    fn draw(&self, cx: &mut TestAppContext) {
        cx.update_window(self.handle, |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
    }

    /// The middle of a cell of the screen, in points of the window.
    fn centre(&self, cx: &mut TestAppContext, row: usize, column: usize) -> gpui_kit::Point<gpui_kit::Pixels> {
        cx.update(|cx| {
            let geometry = &self.view.read(cx).geometry;
            point(geometry.bounds.origin.x + geometry.cell.width * (column as f32 + 0.5), geometry.bounds.origin.y + geometry.cell.height * (row as f32 + 0.5))
        })
    }

    /// The pointer moves there, with ⌘ down or not.
    fn hover(&self, cx: &mut TestAppContext, at: gpui_kit::Point<gpui_kit::Pixels>, command: bool) {
        let modifiers = Modifiers { platform: command, ..Modifiers::none() };
        cx.update_window(self.handle, |_, window, cx| {
            window.dispatch_event(gpui_kit::MouseMoveEvent { position: at, pressed_button: None, modifiers }.to_platform_input(), cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
    }

    /// A press and its release there, as a mouse makes them.
    fn press(&self, cx: &mut TestAppContext, at: gpui_kit::Point<gpui_kit::Pixels>, command: bool) {
        let modifiers = Modifiers { platform: command, ..Modifiers::none() };
        cx.update_window(self.handle, |_, window, cx| {
            window.dispatch_event(
                gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position: at, modifiers, click_count: 1, first_mouse: false }.to_platform_input(),
                cx,
            );
            window.dispatch_event(
                gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position: at, modifiers, click_count: 1 }.to_platform_input(),
                cx,
            );
            window.render_frame(cx);
        })
        .expect("the window is open");
    }

    /// A key of the keyboard, as the window dispatches it.
    fn key(&self, cx: &mut TestAppContext, key: &str) {
        cx.update_window(self.handle, |_, window, cx| window.press(key, cx)).expect("the window is open");
    }

    fn link(&self, cx: &mut TestAppContext) -> Option<Link> {
        cx.update(|cx| self.view.read(cx).hover_link.clone())
    }

    /// The link that waits for an answer: its scheme and its address.
    fn asked(&self, cx: &mut TestAppContext) -> Option<(String, String)> {
        cx.update(|cx| self.view.read(cx).pending_link.as_ref().map(|pending| (pending.scheme.clone(), pending.uri.clone())))
    }

    /// ⌘ and a press on the first character of the first row.
    fn click_link(&self, cx: &mut TestAppContext) {
        let at = self.centre(cx, 0, 2);
        self.hover(cx, at, true);
        self.press(cx, at, true);
    }

    fn seen(&self) -> Vec<String> {
        self.seen.borrow().clone()
    }
}

/// A link that a program marked (`OSC 8`), with its words after it.
fn marked(uri: &str) -> String {
    format!("\x1b]8;;{uri}\x1b\\open me\x1b]8;;\x1b\\ and then some text\r\n")
}

use crate::config::AppLinks::{Always, Ask, Never};

const VSCODE: &str = "vscode://file/Users/me/app/src/main.rs:3:1";

#[gpui_kit::test]
fn with_ask_first_a_command_click_on_a_link_to_a_program_puts_up_the_sheet_and_opens_nothing_until_it_is_answered(cx: &mut TestAppContext) {
    let _window = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 7301, Ask);
    pane.show(cx, &marked(VSCODE));
    let at = pane.centre(cx, 0, 2);

    // The link is seen while ⌘ is down, with the address it goes to, as any link is.
    pane.hover(cx, at, true);
    assert_eq!(pane.link(cx).map(|link| link.uri), Some(VSCODE.to_string()));
    assert_eq!(pane.asked(cx), None, "pointing asks nothing");

    pane.press(cx, at, true);
    assert_eq!(cx.opened_url(), None, "nothing was opened by the press");
    assert_eq!(pane.asked(cx), Some(("vscode".to_string(), VSCODE.to_string())), "the sheet names the kind and the address");
    assert!(pane.seen().is_empty(), "and nothing was sent to the program: {:?}", pane.seen());

    // While the sheet is up the keys are its own: a letter is not typed into the program, and the sheet stays.
    pane.key(cx, "a");
    assert_eq!(pane.asked(cx).map(|(scheme, _)| scheme).as_deref(), Some("vscode"));
    assert!(pane.seen().is_empty(), "{:?}", pane.seen());
    assert_eq!(cx.opened_url(), None);

    // Return is `Open`: the address, whole, and the sheet is gone. Nothing is trusted by it.
    pane.key(cx, "enter");
    assert_eq!(cx.opened_url().as_deref(), Some(VSCODE));
    assert_eq!(pane.asked(cx), None);
    assert!(apps::trusted().is_empty(), "{:?}", apps::trusted());
    assert!(pane.seen().is_empty(), "{:?}", pane.seen());
}

#[gpui_kit::test]
fn escape_and_cancel_open_nothing_and_the_next_press_asks_again(cx: &mut TestAppContext) {
    let _window = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 7302, Ask);
    pane.show(cx, &marked("slack://channel?team=T1&id=C2"));
    pane.click_link(cx);
    assert!(pane.asked(cx).is_some());
    pane.key(cx, "escape");
    assert_eq!((pane.asked(cx), cx.opened_url()), (None, None), "Escape is Cancel");
    pane.click_link(cx);
    assert!(pane.asked(cx).is_some(), "asked again, as it was never said Always");
    cx.update(|cx| pane.view.update(cx, |view, cx| view.cancel_link(cx)));
    assert_eq!((pane.asked(cx), cx.opened_url()), (None, None), "the Cancel button's own answer");
    assert!(apps::trusted().is_empty());
}

#[gpui_kit::test]
fn always_open_this_kind_opens_the_link_keeps_the_kind_and_tells_the_window_and_the_next_link_of_the_kind_opens_at_once(cx: &mut TestAppContext) {
    let _window = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 7303, Ask);
    pane.show(cx, &marked(VSCODE));
    pane.click_link(cx);
    assert!(pane.asked(cx).is_some());
    cx.update(|cx| pane.view.update(cx, |view, cx| view.confirm_link(true, cx)));
    assert_eq!(cx.opened_url().as_deref(), Some(VSCODE), "it was opened as well");
    assert_eq!(pane.asked(cx), None);
    assert_eq!(apps::trusted(), ["vscode"], "the kind is kept, in lower case, once");
    assert_eq!(pane.seen(), ["trusted"], "and the window is told, to keep it in state.json");

    // The same kind opens with no sheet, another kind still asks.
    pane.show(cx, &marked("vscode://file/Users/me/other.rs:9"));
    pane.click_link(cx);
    assert_eq!(cx.opened_url().as_deref(), Some("vscode://file/Users/me/other.rs:9"));
    assert_eq!(pane.asked(cx), None);
    pane.show(cx, &marked("slack://channel?team=T1"));
    pane.click_link(cx);
    assert_eq!(pane.asked(cx).map(|(scheme, _)| scheme).as_deref(), Some("slack"), "trusting one kind trusts no other");
    assert_eq!(pane.seen(), ["trusted"], "nothing more was told");

    // Taken off the list, the kind asks again.
    assert!(apps::forget("vscode"));
    pane.show(cx, &marked(VSCODE));
    pane.click_link(cx);
    assert_eq!(pane.asked(cx).map(|(scheme, _)| scheme).as_deref(), Some("vscode"));
}

#[gpui_kit::test]
fn always_opens_every_kind_at_once_and_never_leaves_the_link_as_text(cx: &mut TestAppContext) {
    let _window = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 7304, Always);
    pane.show(cx, &marked("ssh://host.example"));
    pane.click_link(cx);
    assert_eq!((cx.opened_url().as_deref(), pane.asked(cx)), (Some("ssh://host.example"), None), "Always: no sheet");
    assert!(apps::trusted().is_empty(), "and nothing is kept: the setting is the whole answer");

    // Never: the link is not a link, the press does nothing, and a kind that was trusted before does not weigh against it.
    pane.set(cx, Never);
    assert!(apps::trust("ssh"));
    pane.show(cx, &marked("ssh://other.example"));
    let at = pane.centre(cx, 0, 2);
    pane.hover(cx, at, true);
    assert_eq!(pane.link(cx), None, "left as text");
    pane.press(cx, at, true);
    assert_eq!(pane.asked(cx), None);
    assert_eq!(cx.opened_url().as_deref(), Some("ssh://host.example"), "the address of Always is still the last that was opened: nothing new was");
}

#[gpui_kit::test]
fn some_schemes_are_a_link_under_no_setting_and_the_prompt_mark_is_never_one(cx: &mut TestAppContext) {
    let _window = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 7306, Always);
    for refused in ["javascript:alert(1)", "vbscript:x", "data:text/html,x", "git+ssh://host/repo", "cursio-mark:prompt", "cursio://anything"] {
        pane.show(cx, &marked(refused));
        let at = pane.centre(cx, 0, 2);
        pane.hover(cx, at, true);
        assert_eq!(pane.link(cx), None, "{refused} is plain text");
        pane.press(cx, at, true);
        assert_eq!((pane.asked(cx), cx.opened_url()), (None, None), "{refused}");
    }
}

#[gpui_kit::test]
fn the_web_is_never_asked_about_whatever_the_setting_is(cx: &mut TestAppContext) {
    let _window = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 7310, Ask);
    for setting in [Ask, Always, Never] {
        pane.set(cx, setting);
        // A marked link, and one written out in the text.
        let marked_address = format!("https://example.com/marked?setting={setting:?}");
        pane.show(cx, &marked(&marked_address));
        pane.click_link(cx);
        assert_eq!((cx.opened_url(), pane.asked(cx)), (Some(marked_address), None), "{setting:?}: marked");
        let written_address = format!("https://example.com/written/{setting:?}");
        pane.show(cx, &format!("see {written_address} now\r\n"));
        let at = pane.centre(cx, 0, 8);
        pane.hover(cx, at, true);
        pane.press(cx, at, true);
        assert_eq!((cx.opened_url(), pane.asked(cx)), (Some(written_address), None), "{setting:?}: written");
    }
}

#[gpui_kit::test]
fn a_mail_address_written_in_the_text_is_a_link_to_a_program_and_asks_first(cx: &mut TestAppContext) {
    let _window = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 7320, Ask);
    pane.show(cx, "write to mailto:me@example.com now\r\n");
    let at = pane.centre(cx, 0, 12);
    pane.hover(cx, at, true);
    assert_eq!(pane.link(cx).map(|link| link.uri).as_deref(), Some("mailto:me@example.com"));
    pane.press(cx, at, true);
    assert_eq!(cx.opened_url(), None);
    assert_eq!(pane.asked(cx), Some(("mailto".to_string(), "mailto:me@example.com".to_string())));
}

#[gpui_kit::test]
fn a_web_link_goes_to_the_system_unless_the_setting_says_cursio_browser(cx: &mut TestAppContext) {
    let _window = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 7330, Ask);
    let address = "https://example.com/docs?page=1";
    pane.show(cx, &marked(address));
    pane.click_link(cx);
    assert_eq!(cx.opened_url().as_deref(), Some(address), "the system opens it, as it always did");
    assert!(pane.seen().is_empty(), "and the window is told of nothing: {:?}", pane.seen());
    pane.set_web(cx, crate::config::WebLinks::System);
    pane.click_link(cx);
    assert!(pane.seen().is_empty(), "said again: the system, and the window is told of nothing");
}

#[gpui_kit::test]
fn with_cursio_browser_a_web_link_is_the_windows_to_open_and_the_system_is_not_asked_and_a_link_to_a_program_is_answered_as_it_was(cx: &mut TestAppContext) {
    let _window = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 7331, Ask);
    pane.set_web(cx, crate::config::WebLinks::Cursio);
    let mut wanted = Vec::new();
    for setting in [Ask, Always, Never] {
        pane.set(cx, setting);
        // A marked link, and one written out in the text: both are the window's, whole, whatever `app_links` says (the web never asks).
        let marked_address = format!("https://example.com/marked?setting={setting:?}");
        pane.show(cx, &marked(&marked_address));
        pane.click_link(cx);
        wanted.push(format!("open web {marked_address}"));
        let written_address = format!("https://example.com/written/{setting:?}");
        pane.show(cx, &format!("see {written_address} now\r\n"));
        let at = pane.centre(cx, 0, 8);
        pane.hover(cx, at, true);
        pane.press(cx, at, true);
        wanted.push(format!("open web {written_address}"));
        assert_eq!((cx.opened_url(), pane.asked(cx)), (None, None), "{setting:?}: nothing was handed to the system, and nothing was asked");
    }
    assert_eq!(pane.seen(), wanted, "the window was told of each, in the order they were pressed");

    // A link to another program is the key `app_links`' as before: it asks, and what it opens is the system's.
    pane.set(cx, Ask);
    pane.show(cx, &marked(VSCODE));
    pane.click_link(cx);
    assert_eq!(pane.asked(cx), Some(("vscode".to_string(), VSCODE.to_string())), "the sheet asks, as it did");
    pane.key(cx, "enter");
    assert_eq!(cx.opened_url().as_deref(), Some(VSCODE), "Open hands the address to the system");
    assert_eq!(pane.seen(), wanted, "and the window was not told of it");
    // A link that is under no setting stays text, and so does a web address that the system would not be given either.
    pane.set(cx, Always);
    pane.show(cx, &marked("javascript:alert(1)"));
    let at = pane.centre(cx, 0, 2);
    pane.hover(cx, at, true);
    assert_eq!(pane.link(cx), None, "javascript: is plain text");
}
