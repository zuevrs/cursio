//! The banner at the top of a page (b3525): a title, the words under it and the acts at its end. The Keyboard page opens with one while the file has a problem with its keys (the
//! quiet red lines it had said the same, one line each, with no way to the file), and has none while the table is right.

use super::keyboard_page::touch;
use super::*;

#[gpui_kit::test]
fn a_keys_table_with_a_slip_opens_the_keyboard_page_with_a_banner_that_says_it_and_leads_to_the_file(cx: &mut TestAppContext) {
    let config = Config::parse("[keys]\nno_such_command = \"ctrl-b\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Shortcuts, &config);
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.items(Page::Shortcuts, window, cx))).expect("the window is open");
    // The first thing on the page, with what the file got wrong under its title; the quiet red line that said the same is gone.
    match items.first() {
        Some(Item::Banner(banner)) => {
            assert_eq!(banner.name, "keys");
            assert!(banner.title.contains('1'), "the title counts the one slip: {:?}", banner.title);
            assert!(banner.words.iter().any(|line| line.contains("no_such_command")), "the slip is named: {:?}", banner.words);
            assert_eq!(banner.actions.len(), 1, "the way to the file is the one act");
        }
        _ => panic!("the page opens with the banner"),
    }
    assert!(items.iter().all(|item| !matches!(item, Item::Trouble(_))), "the same words are not said twice");
    let boxes = drawn(cx, handle);
    for name in ["settings-banner-keys", "keys-banner-config"] {
        assert!(boxes.has(name), "{name} is on the page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("banner")).collect::<Vec<_>>());
    }
    // A press on the link asks the window for the file, and writes nothing.
    let (picked, _picking) = listen(cx, &view);
    let opened = Rc::new(std::cell::Cell::new(0));
    let heard = opened.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &SettingsEvent, _| {
            if matches!(event, SettingsEvent::OpenFile) {
                heard.set(heard.get() + 1);
            }
        })
    });
    touch(cx, handle, &view, "keys-banner-config");
    assert_eq!(opened.get(), 1, "the link opens the settings file");
    assert!(picked.borrow().is_empty(), "opening the file changes no setting: {:?}", picked.borrow());
}

#[gpui_kit::test]
fn a_table_that_is_right_has_no_banner(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Shortcuts, &Config::default());
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.items(Page::Shortcuts, window, cx))).expect("the window is open");
    assert!(items.iter().all(|item| !matches!(item, Item::Banner(_))), "nothing is wrong, so nothing is said");
    assert!(!drawn(cx, handle).has("settings-banner-keys"));
}
