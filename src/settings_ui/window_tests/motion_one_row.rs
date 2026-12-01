//! Settings, Appearance: how much the window moves has ONE row, `Animation style` (his A1163d, "the same thing twice": a row of Automatic, On and Off over the system's wish for less motion stood
//! above a row that could say Off too, and two rows could both stop the same animation). The key `reduce_motion` is still read as it always was, so a file that says it moves less, but Settings
//! writes no word of it: no press of the page picks one, and the readout still says what the file has.

use super::*;

#[gpui_kit::test]
fn how_much_the_window_moves_has_one_row_and_no_second_row_over_it(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Appearance, &Config::default());
    let boxes = drawn(cx, handle);
    for name in ["animation-style-snappy", "animation-style-natural", "animation-style-off", "settings-row-animation-style"] {
        assert!(boxes.has(name), "{name} is on the Appearance page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("motion") || name.contains("animation")).collect::<Vec<_>>());
    }
    let second: Vec<_> = boxes.0.keys().filter(|name| name.contains("reduce-motion")).collect();
    assert!(second.is_empty(), "no second row of motion over the style: {second:?}");
}

#[gpui_kit::test]
fn the_readout_says_the_word_the_file_has(cx: &mut TestAppContext) {
    for (text, word) in [("", "auto"), ("reduce_motion = \"on\"\n", "on"), ("reduce_motion = \"off\"\n", "off")] {
        let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &Config::parse(text).unwrap());
        assert!(said(cx, &view).contains(&format!("reduce motion: {word}\n")), "{text:?}: {}", said(cx, &view));
        // The other rows of the page say what they said.
        assert!(said(cx, &view).contains("text contrast: normal"), "{}", said(cx, &view));
    }
}

#[gpui_kit::test]
fn the_search_finds_the_one_row_by_what_a_person_who_wants_no_animations_would_type(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    for query in ["reduce motion", "animations", "animation", "less motion", "glide"] {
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
        assert!(!found.iter().any(|(_, title, ..)| *title == "Reduce motion"), "{query:?}: the row that said it twice is gone: {found:?}");
    }
}

#[test]
fn a_file_that_says_it_moves_less_still_stops_the_animation_of_the_one_row() {
    use crate::config::{AnimationStyle, ReduceMotion};
    // The older key is read as it always was, and the one row says that nothing moves while it holds.
    let config = Config::parse("animation_style = \"natural\"\nreduce_motion = \"on\"\n").unwrap();
    assert_eq!((config.animation_style, config.reduce_motion), (AnimationStyle::Natural, ReduceMotion::On));
    assert!(super::super::terminal_page::animation_disabled(config.animation_style, config.reduce_motion, false));
    assert!(super::super::terminal_page::animation_style_words(&config, false).contains("Animation is currently disabled"));
    // A style that says Off is disabled whatever the older key says, and a style that moves is not while the older key says nothing.
    assert!(super::super::terminal_page::animation_disabled(AnimationStyle::Off, ReduceMotion::Off, false));
    assert!(!super::super::terminal_page::animation_disabled(AnimationStyle::Natural, ReduceMotion::Auto, false));
}
