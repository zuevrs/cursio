//! A key that is held repeats, and a repeat is nobody's second press (`is_held`): Enter on a link of the foot of a page (the way to the config file, the way to the guide) asked for the file
//! at every repeat, so a hand that rests on the key a moment too long had the file opened again and again.

use super::*;

/// One key-down as a held key sends it: every one after the first has `is_held`.
fn key_down(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str, is_held: bool) {
    cx.update_window(handle, |_, window, cx| {
        let keystroke = crate::testkit::keys::parse(keys).expect("a keystroke");
        window.dispatch_event(gpui_kit::PlatformInput::KeyDown(gpui_kit::KeyDownEvent { keystroke, is_held, prefer_character_input: false }), cx);
    })
    .expect("the window is open");
    drawn(cx, handle);
}

#[gpui_kit::test]
fn an_enter_that_is_held_on_the_link_to_the_config_file_asks_for_the_file_once_and_not_at_every_repeat(cx: &mut TestAppContext) {
    let config = Config::parse("[keys]\nno_such_command = \"ctrl-b\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Shortcuts, &config);
    assert!(drawn(cx, handle).has("keys-banner-config"), "the page opens with its banner and the link to the file");
    let opened = Rc::new(std::cell::Cell::new(0));
    let heard = opened.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &SettingsEvent, _| {
            if matches!(event, SettingsEvent::OpenFile) {
                heard.set(heard.get() + 1);
            }
        })
    });
    // The keyboard is on the link, as a hand that tabs to it puts it there.
    cx.update_window(handle, |_, window, cx| {
        let link = view.update(cx, |view, cx| view.stop("keys-banner-config", cx));
        window.focus(&link, cx);
    })
    .expect("the window is open");
    drawn(cx, handle);
    key_down(cx, handle, "enter", false);
    assert_eq!(opened.get(), 1, "the press asks the window for the file");
    // The key stays down: four repeats come behind the press.
    for _ in 0..4 {
        key_down(cx, handle, "enter", true);
    }
    assert_eq!(opened.get(), 1, "a repeat is nobody's second press");
}
