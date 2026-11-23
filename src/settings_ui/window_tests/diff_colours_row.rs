//! Settings, Appearance: the row `Diff colours` in the group `Window style`, after `Text contrast`: a chip and a list of three words, Standard (green and red, as a change was always drawn), Colour-blind (a
//! pair that stays two colours for a person who does not see green or red) and High contrast (marks that read 7 to 1 and a heavier fill). A press on a word picks it and writes nothing else,
//! what the file then says is what a change is drawn in (`Theme::with_diff_colours`), the readout says it, and the search finds the row.

use super::cursor_rows::into_view;
use super::keyboard_page::touch;
use super::*;
use crate::config::DiffColours;

#[gpui_kit::test]
fn a_press_picks_that_word_and_the_file_it_writes_draws_a_change_as_the_word_says(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let boxes = drawn(cx, handle);
    for name in ["select-diff-colours", "settings-row-diff-colours"] {
        assert!(boxes.has(name), "{name} is on the Appearance page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("diff")).collect::<Vec<_>>());
    }
    let (picked, _listening) = listen(cx, &view);
    let theme = crate::theme::Theme::from_scheme(crate::theme::schemes::default_for(crate::theme::Appearance::Dark));
    for (name, word) in [("diff-colours-colour-blind", DiffColours::ColourBlind), ("diff-colours-high-contrast", DiffColours::HighContrast), ("diff-colours-standard", DiffColours::Standard)] {
        // The words are a list under the chip: it is opened, and a word of it is pressed.
        into_view(cx, handle, &view, "select-diff-colours");
        touch(cx, handle, &view, "select-diff-colours");
        assert!(drawn(cx, handle).has(name), "{name} is a word of the list under the chip");
        click(cx, handle, name);
        assert_eq!(picked.borrow().last(), Some(&Pick::DiffColours(word)), "a press on {name} picks its word and nothing else");
        // What the file says after the press, read back as the window reads it, and the colour of an added line that the window then draws.
        let written = crate::config_edit::apply("theme = \"dark\"\n", &Pick::DiffColours(word).changes()).unwrap();
        assert!(written.contains("theme = \"dark\""), "what the file had is as it was: {written}");
        let read = Config::parse(&written).unwrap().diff_colours;
        assert_eq!(read, word, "{written}");
        let drawn_in = theme.with_diff_colours(read);
        assert_eq!(drawn_in.diff_add() == theme.ok, word == DiffColours::Standard, "{word:?}: an added line is drawn in the green of the look only at standard");
        assert_eq!(drawn_in.diff_del() == theme.danger, word == DiffColours::Standard, "{word:?}: and a removed one in its red");
    }
    assert_eq!(picked.borrow().len(), 3, "one pick for each press: {:?}", picked.borrow());
}

#[gpui_kit::test]
fn the_readout_says_the_word_the_file_has(cx: &mut TestAppContext) {
    for (text, word) in [("", "standard"), ("diff_colours = \"colour_blind\"\n", "colour_blind"), ("diff_colours = \"high_contrast\"\n", "high_contrast")] {
        let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &Config::parse(text).unwrap());
        assert!(said(cx, &view).contains(&format!("diff colours: {word}\n")), "{text:?}: {}", said(cx, &view));
        // The other rows of the page say what they said.
        assert!(said(cx, &view).contains("text contrast: normal"), "{}", said(cx, &view));
    }
}

#[gpui_kit::test]
fn the_search_finds_the_row_by_what_a_person_who_cannot_tell_green_from_red_would_type(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    for query in ["diff colours", "colour blind", "colorblind", "red green", "high contrast"] {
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
        assert!(found.iter().any(|(page, title, ..)| *page == Page::Appearance && *title == "Diff colours"), "{query:?}: {found:?}");
    }
}
