//! Settings, Appearance: how much the window moves has ONE row, `Animation style` (his A1163d, "the same thing twice": a row of Automatic, On and Off over the system's wish for less motion stood
//! above a row that could say Off too, and two rows could both stop the same animation). The key `reduce_motion` is still read as it always was, so a file that says it moves less, but Settings
//! writes no word of it: no press of the page picks one, and the readout still says what the file has. A file that says `On` holds every animation still with no row to turn it off, so a press on a
//! word of the one row takes that key out of the file as well (`terminal_page::frees_motion`).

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

#[gpui_kit::test]
fn a_press_on_a_word_of_the_row_lets_go_of_the_older_word_that_holds_the_animation_still(cx: &mut TestAppContext) {
    use super::keyboard_page::touch;
    use crate::config::AnimationStyle;
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::parse("reduce_motion = \"on\"\n").unwrap());
    let (picked, _listening) = listen(cx, &view);
    // The file says On: the word that is pressed is picked, and the older key is taken out of the file with it.
    touch(cx, handle, &view, "animation-style-natural");
    assert_eq!(*picked.borrow(), [Pick::AnimationStyle(AnimationStyle::Natural), Pick::ResetRow(vec![("", "reduce_motion")])]);
    // The file came back without the key: the next press is only the word.
    let said = Config { animation_style: AnimationStyle::Natural, ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&said, ThemeChoice::Auto, cx))).unwrap();
    picked.borrow_mut().clear();
    touch(cx, handle, &view, "animation-style-snappy");
    assert_eq!(*picked.borrow(), [Pick::AnimationStyle(AnimationStyle::Snappy)]);
    // A file that says Off, which holds nothing still, has nothing to let go of.
    let off = Config::parse("reduce_motion = \"off\"\n").unwrap();
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&off, ThemeChoice::Auto, cx))).unwrap();
    picked.borrow_mut().clear();
    touch(cx, handle, &view, "animation-style-off");
    assert_eq!(*picked.borrow(), [Pick::AnimationStyle(AnimationStyle::Off)]);
}

#[test]
fn the_press_that_lets_go_of_the_older_word_leaves_the_file_with_the_style_and_without_the_key() {
    use crate::config::{AnimationStyle, ReduceMotion};
    use crate::config_edit::apply;
    let frees = |text: &str, pick: &Pick| super::super::terminal_page::frees_motion(pick, &Config::parse(text).unwrap());
    let first = Pick::AnimationStyle(AnimationStyle::Natural);
    assert_eq!(frees("reduce_motion = \"on\"\n", &first), Some(Pick::ResetRow(vec![("", "reduce_motion")])));
    for (text, why) in [("reduce_motion = \"off\"\n", "Off holds nothing still"), ("reduce_motion = \"auto\"\n", "Automatic is the system's own word"), ("", "no line at all")] {
        assert_eq!(frees(text, &first), None, "{why}");
    }
    assert_eq!(frees("reduce_motion = \"on\"\n", &Pick::TintWithTheme(true)), None, "only the words of this row let it go");
    // Both picks, one after the other as the window sends them, on a file with a comment and another line of the person's (a comment over the key that goes is its own and goes with it).
    let before = "reduce_motion = \"on\"\nanimation_style = \"snappy\"\n# my own line\ntint_with_theme = false\n";
    let also = frees(before, &first).expect("the file says On");
    let mut text = before.to_string();
    for pick in [&first, &also] {
        text = apply(&text, &pick.changes()).unwrap();
    }
    let after = Config::parse(&text).unwrap();
    assert_eq!((after.animation_style, after.reduce_motion), (AnimationStyle::Natural, ReduceMotion::Auto), "{text}");
    assert!(text.contains("# my own line") && text.contains("tint_with_theme = false") && !text.contains("reduce_motion"), "{text}");
}
