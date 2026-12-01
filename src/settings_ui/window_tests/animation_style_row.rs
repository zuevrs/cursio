//! Settings, Appearance: the row `Animation style`, the one row of motion (`motion_one_row.rs`): Snappy, Natural and Off in a track. A press on a word that is not chosen picks it and nothing else, the file
//! decides which word is lit (and the dump says it), and the search finds the row by the words of a person who wants the panes to bounce or to stop moving.

use super::keyboard_page::touch;
use super::*;
use crate::config::AnimationStyle;

#[gpui_kit::test]
fn a_press_on_a_word_that_is_not_chosen_picks_it_and_the_file_decides_which_is_chosen(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let boxes = drawn(cx, handle);
    for name in ["animation-style-snappy", "animation-style-natural", "animation-style-off"] {
        assert!(boxes.has(name), "{name} is on the Appearance page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("animation")).collect::<Vec<_>>());
    }
    let (picked, _listening) = listen(cx, &view);
    // The file says nothing, which is Snappy: the other two words pick themselves.
    touch(cx, handle, &view, "animation-style-natural");
    touch(cx, handle, &view, "animation-style-off");
    assert_eq!(*picked.borrow(), [Pick::AnimationStyle(AnimationStyle::Natural), Pick::AnimationStyle(AnimationStyle::Off)]);
    // The file says natural: Snappy and Off are the words to press.
    let said = Config { animation_style: AnimationStyle::Natural, ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&said, ThemeChoice::Auto, cx))).unwrap();
    assert!(super::said(cx, &view).contains("animation style: natural\n"), "{}", super::said(cx, &view));
    picked.borrow_mut().clear();
    touch(cx, handle, &view, "animation-style-snappy");
    assert_eq!(*picked.borrow(), [Pick::AnimationStyle(AnimationStyle::Snappy)]);
}

#[gpui_kit::test]
fn the_dump_says_the_style_the_file_has(cx: &mut TestAppContext) {
    for style in AnimationStyle::ALL {
        let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &Config { animation_style: style, ..Config::default() });
        assert!(said(cx, &view).contains(&format!("animation style: {}\n", style.word())), "{style:?}: {}", said(cx, &view));
    }
}

#[gpui_kit::test]
fn the_search_finds_the_row_by_what_a_person_who_wants_the_panes_to_bounce_or_to_stop_would_type(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["animation style", "bounce", "overshoot", "snappy", "natural", "instant"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                // The field keeps what was typed before: each query is typed into an empty one.
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let found = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(found.iter().any(|(page, title, ..)| *page == Page::Appearance && *title == "Animation style"), "{query:?}: {found:?}");
    }
}
