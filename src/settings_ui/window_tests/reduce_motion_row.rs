//! Settings, Appearance: the row `Reduce motion` in the group `Window style`, after `Text contrast` and before the import. The key has been in the file since b269 and no row said it:
//! three words, Automatic (what the system says), On (tabs and panels change at once, whatever the system says) and Off (the usual motion, whatever the system says). A press picks that
//! word and writes nothing else, what the file then says is what the window does with it (`access::motion_reduced`), the readout says it, and the search finds the row.

use super::keyboard_page::touch;
use super::*;
use crate::config::ReduceMotion;

#[gpui_kit::test]
fn a_press_picks_that_word_and_the_file_it_writes_moves_the_window_as_the_word_says(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let boxes = drawn(cx, handle);
    for name in ["reduce-motion-automatic", "reduce-motion-on", "reduce-motion-off", "settings-row-reduce-motion"] {
        assert!(boxes.has(name), "{name} is on the Appearance page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("motion")).collect::<Vec<_>>());
    }
    let (picked, _listening) = listen(cx, &view);
    for (name, word) in [("reduce-motion-on", ReduceMotion::On), ("reduce-motion-off", ReduceMotion::Off), ("reduce-motion-automatic", ReduceMotion::Auto)] {
        touch(cx, handle, &view, name);
        assert_eq!(picked.borrow().last(), Some(&Pick::ReduceMotion(word)), "a press on {name} picks its word and nothing else");
        // What the file says after the press, read back as the window reads it, and what the window does with it, with the system asking for less motion and not.
        let written = crate::config_edit::apply("theme = \"dark\"\n", &Pick::ReduceMotion(word).changes()).unwrap();
        assert!(written.contains("theme = \"dark\""), "what the file had is as it was: {written}");
        let read = Config::parse(&written).unwrap().reduce_motion;
        assert_eq!(read, word, "{written}");
        for system in [false, true] {
            let still = match word {
                ReduceMotion::On => true,
                ReduceMotion::Off => false,
                ReduceMotion::Auto => system,
            };
            assert_eq!(crate::access::motion_reduced(read, system), still, "{word:?}, and the system asks for less motion: {system}");
        }
    }
    assert_eq!(picked.borrow().len(), 3, "one pick for each press: {:?}", picked.borrow());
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
fn the_search_finds_the_row_by_what_a_person_who_wants_no_animations_would_type(cx: &mut TestAppContext) {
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
        assert!(found.iter().any(|(page, title, ..)| *page == Page::Appearance && *title == "Reduce motion"), "{query:?}: {found:?}");
    }
}
