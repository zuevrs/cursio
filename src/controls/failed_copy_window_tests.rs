//! The `Copy` beside the reason of a failed block (b3394), in a window: the press puts the sentence of the block and all that the program said on the clipboard, with the secrets
//! taken out, and a block of the window's own words has none. (What is copied is `failed_copy_tests`.)

use super::*;
use crate::theme::Theme;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AppContext as _, Context, PlatformInput, Render, TestAppContext, WindowOptions};
use std::collections::BTreeMap;

const SAID: &str = "ssh: connect to host devbox.internal.example port 22: Connection refused\n  at dial (net.js:7)\nAPI_KEY=hunter2xyz";

/// A panel 260 points wide with a failure in it that a program said, or the window's own words.
struct Dock {
    program: bool,
}

impl Render for Dock {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::new(crate::theme::Appearance::Dark);
        let why = if self.program { Why::said(SAID, "Menlo") } else { Why::plain("Install Git, then try again") };
        let block = StateBlock::failed(Room::Panel, "The files did not load", why, Way::retry("state-copy-retry", |_, _, _| {}), &theme).named("state-copy");
        div().w(px(260.0)).h(px(300.0)).flex().flex_col().child(block)
    }
}

fn press(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    let position = gpui_kit::point(px(x), px(y));
    let (down, up) = (
        gpui_kit::MouseDownEvent { button: MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false },
        gpui_kit::MouseUpEvent { button: MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 },
    );
    window.dispatch_event(PlatformInput::MouseDown(down), cx);
    window.dispatch_event(PlatformInput::MouseUp(up), cx);
    window.render_frame(cx);
}

/// The block drawn until it settles: `[x, y, w, h]` of what it names, by name, and the window to press in.
fn drawn(cx: &mut TestAppContext, program: bool) -> (gpui_kit::AnyWindowHandle, BTreeMap<String, [f32; 4]>) {
    let (handle, _view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Dock { program })).expect("a window")
    });
    let mut seen = BTreeMap::new();
    for _ in 0..8 {
        crate::probe::forget_named("state-copy");
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
        seen = crate::probe::all()
            .lines()
            .filter_map(|line| {
                let (name, rest) = line.split_once(": ")?;
                let at: Vec<f32> = rest.split_whitespace().filter_map(|number| number.parse().ok()).collect();
                (name.starts_with("state-copy") && at.len() == 4).then(|| (name.to_string(), [at[0], at[1], at[2], at[3]]))
            })
            .collect();
        if ["state-copy-title", "state-copy-retry"].iter().all(|name| seen.contains_key(*name)) {
            break;
        }
    }
    assert!(seen.contains_key("state-copy-retry"), "the block was not drawn: {seen:?}");
    (handle, seen)
}

#[gpui_kit::test]
fn the_copy_beside_the_reason_puts_the_sentence_and_all_that_was_said_on_the_clipboard_without_the_secret(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let (handle, seen) = drawn(cx, true);
    let (copy, why) = (seen.get("state-copy-copy").copied().expect("the Copy is drawn"), seen["state-copy-why"]);
    assert!(copy[0] >= why[0] + why[2] - 1.0 && copy[1] < why[1] + why[3], "it stands beside the reason, at the right of it: {copy:?} {why:?}");
    cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("before".to_string())));
    cx.update_window(handle, |_, window, cx| press(window, cx, copy[0] + copy[2] / 2.0, copy[1] + copy[3] / 2.0)).expect("the window is open");
    let copied = cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text())).expect("something was copied");
    assert!(copied.starts_with("The files did not load\n"), "the sentence of the block first: {copied}");
    assert!(copied.contains("port 22: Connection refused") && copied.contains("at dial (net.js:7)"), "all that was said, the line that is shown and the lines that are not: {copied}");
    assert!(!copied.contains("hunter2xyz"), "the secret is not copied: {copied}");
    crate::probe::forget_named("state-copy");
}

#[gpui_kit::test]
fn a_block_of_the_windows_own_words_has_no_copy(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let (_, seen) = drawn(cx, false);
    assert!(!seen.contains_key("state-copy-copy"), "the line says all of it: {seen:?}");
    crate::probe::forget_named("state-copy");
}
