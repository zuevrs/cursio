//! `⇧↵` on a row of the palette that stands for some text (a path, a command) copies it, and the palette goes. The window is told that something was copied (`PaletteEvent::Copied`) before it is
//! told that the palette is done (`Dismiss`), so that it can say so, as every other copy of the window does. In GPUI's test context, with the list of recent paths.

use super::*;
use crate::theme::Appearance;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

/// The list of `Insert recent path...` with two folders in it, and what the window hears of it, one word for each event.
fn open(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Palette>, Rc<RefCell<Vec<&'static str>>>) {
    let (handle, palette) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let entries = ["alpha", "beta"].iter().map(|name| Entry::recent_path(Path::new(&format!("/work/{name}")), "~/work", true)).collect();
            cx.new(|cx| Palette::recent_paths(entries, "nothing".to_string(), Theme::new(Appearance::Dark), window, cx))
        })
        .expect("a window")
    });
    let heard = Rc::new(RefCell::new(Vec::new()));
    let log = heard.clone();
    cx.update(|cx| {
        cx.subscribe(&palette, move |_, event: &PaletteEvent, _| {
            log.borrow_mut().push(match event {
                PaletteEvent::Copied => "copied",
                PaletteEvent::Dismiss => "dismiss",
                _ => "other",
            });
        })
        .detach();
    });
    (handle, palette, heard)
}

#[gpui_kit::test]
fn shift_return_on_a_row_that_stands_for_text_copies_it_and_says_so_before_the_palette_goes(cx: &mut TestAppContext) {
    let (handle, palette, heard) = open(cx);
    cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("before".to_string())));
    let event = KeyDownEvent { keystroke: crate::testkit::keys::parse("shift-enter").expect("a key"), is_held: false, prefer_character_input: false };
    cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.key_down(&event, window, cx))).expect("the window is open");
    let copied = cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text())).expect("the press copied something");
    assert!(copied.contains("/work/"), "what the row stands for is on the clipboard: {copied}");
    assert_eq!(*heard.borrow(), ["copied", "dismiss"], "the window is told what was done, and then that the palette is done");
}
