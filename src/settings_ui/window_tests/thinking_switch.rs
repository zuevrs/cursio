//! The thoughts of the agent on the Agents page, which are a word of the one choice `What a Thread shows` since his A1163d (they were the switch `Show thinking`): `No thinking` and `Answers only`
//! put them out, the other words leave them in, and the older `show_thoughts` is still read where the choice has none of those two words. The helper `page_down_to` is the one that the tests of the rows
//! under the fold use. That the search finds the row is the lock-step test of `searchable_of`, the table `SEARCHED` of `agents_calm.rs` and the script `thought_switch_gui.sh`. What the choice does to a Thread is in
//! `chat_ui/window_tests/thoughts_off.rs`.

use super::*;

/// The page taken down to a control that is under the fold, as a script would scroll, and drawn again. The body is the window the page is
/// seen through and it does not move, so the control's place in the page is its distance from the top of the body and what the page is
/// already taken down by (the page is taken down again after the file is read again, and it stays where it was).
pub(super) fn page_down_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) -> Drawn {
    let first = drawn(cx, handle);
    let (body, at) = (first.at("settings-body"), first.at(name));
    let gone = cx.update(|cx| -f32::from(view.read(cx).scroll.offset().y));
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.scroll.set_offset(gpui_kit::point(px(0.0), px(-(at.y - body.y + gone - 150.0).max(0.0))));
            cx.notify();
        });
    })
    .expect("the window is open");
    drawn(cx, handle)
}
