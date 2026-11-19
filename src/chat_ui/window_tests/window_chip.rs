//! The chip of a window that a key took the picture of (b2604), in the field of a Thread: it is ONE chip called by the app and the title of the window, the file under it says
//! them, the same window again is the same chip, another window is another, and a Thread that cannot keep it takes none and keeps nothing. What the rules under the chip are is
//! `window_chip/tests.rs`; how it comes with the picture from the key is `workspace::capture_door_tests`.
use super::*;
use crate::glimpse::Glimpse;

#[gpui_kit::test]
fn a_window_is_one_chip_called_by_its_app_and_title_and_the_file_under_it_says_them(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    forget_told();
    let glimpse = Glimpse::new("Notes", "Shopping list", Some("Milk\nEggs"));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        assert!(view.update(cx, |view, cx| view.add_window(&glimpse, cx)));
        let field = view.read(cx);
        assert_eq!(field.files.len(), 1);
        let pill = field.files[0].pill.clone().expect("a pill");
        assert_eq!((pill.kind, pill.label.as_str()), (context::Kind::Window, "Notes \u{b7} Shopping list"));
        assert_eq!(pill.tip.as_deref(), Some("Window of Notes\nShopping list\nIts text goes along: 9 characters"));
        assert_eq!(std::fs::read_to_string(&field.files[0].path).unwrap(), glimpse.words());
        let name = Path::new(&field.files[0].path).file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.starts_with("window-") && name.ends_with(".md"), "{name}");
        assert!(field.draft(cx).is_empty(), "no word of it is in the field: {:?}", field.draft(cx));
        // The same window again is the same file, for the words are the same.
        assert!(view.update(cx, |view, cx| view.add_window(&glimpse, cx)));
        assert_eq!(view.read(cx).files.len(), 1);
        // Another window is another chip.
        assert!(view.update(cx, |view, cx| view.add_window(&Glimpse::new("Safari", "Docs", None), cx)));
        assert_eq!(view.read(cx).chips(), ["window: Notes \u{b7} Shopping list", "window: Safari \u{b7} Docs"]);
        assert!(said_so().is_empty(), "nothing is said to the agent until Send is pressed: {:?}", said_so());
        let drawn = frames_of(window, cx);
        assert!(drawn.contains_key("chat-context-0") && drawn.contains_key("chat-context-1"), "{:?}", drawn.keys().collect::<Vec<_>>());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thread_on_another_computer_takes_no_chip_of_a_window_and_keeps_nothing(cx: &mut TestAppContext) {
    let (_guard, _handle, _terminal, view) = chat_window(cx, true, Vec::new());
    view.update(cx, |view, _| view.local = false);
    let added = cx.update(|cx| view.update(cx, |view, cx| view.add_window(&Glimpse::new("Notes", "x", None), cx)));
    assert!(!added, "a file of this computer is no file of that one");
    cx.update(|cx| assert!(view.read(cx).files.is_empty()));
}

#[gpui_kit::test]
fn the_chip_of_a_window_that_was_kept_in_a_draft_is_called_by_its_file_again(cx: &mut TestAppContext) {
    let (_guard, _handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let glimpse = Glimpse::new("Notes", "Shopping list", None);
    let path = cx.update(|cx| {
        view.update(cx, |view, cx| {
            assert!(view.add_window(&glimpse, cx));
            view.files[0].path.clone()
        })
    });
    // What a card draws from the file alone (a message that was sent, a draft that is brought back) is the same name and the same words.
    assert_eq!(crate::chat_ui::window_chip::sent_words(&path), Some(("Notes \u{b7} Shopping list".to_string(), "Window of Notes\nShopping list".to_string())));
}
