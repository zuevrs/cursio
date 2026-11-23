//! The row `Display language` of the General page (his A1062f, 2026-11-22; `Language` is the row of the Dictation page, and a title stands on one page only): the key `language` was in the file alone, and a person who wanted the words in Russian had to know that. One row
//! at the end of the group under `Startup`, three words (`English`, `Русский`, `Automatic`, the two languages each in its own), ONE quiet line under it that says when a choice is seen,
//! and the key written as the other choices write theirs (`Pick::Language`). What the window does with the key is `i18n.rs`, which reads it once when Cursio starts; the script
//! `settings_language_gui.sh` presses the three as a person would and reads the file.

use super::*;
use crate::config::Language;

/// The page taken down to a control that is under the fold, as a script would scroll, and drawn again (see `new_page_switch.rs`).
fn page_down_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) -> Drawn {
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

/// The window is told what the file says now, as it is when the file is read again after a press.
fn show(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, language: Language) {
    let config = Config { language, ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&config, ThemeChoice::Auto, cx))).expect("the window is open");
}

#[gpui_kit::test]
fn the_general_page_ends_with_one_row_display_language_and_the_one_line_that_says_when_a_choice_is_seen(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::General, window, cx);
            let rows: Vec<&Row> = items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row) } else { None }).collect();
            let titles: Vec<&str> = rows.iter().map(|row| row.title).collect();
            let at: Vec<usize> = titles.iter().enumerate().filter(|(_, title)| **title == "Display language").map(|(at, _)| at).collect();
            assert_eq!(at.len(), 1, "one row: {titles:?}");
            // Mended to the NEW fact (b3797, the pack small_decisions, and the rows that ask first): the language is no longer the last row of the page. The switch `Hide emails and
            // custom model names` stands right after it as the last row of the first card, and the rows that ask before closing, unpinning or archiving are the card under that.
            assert_eq!(titles.get(at[0] + 1), Some(&"Hide emails and custom model names"), "the switch that hides emails comes right after it: {titles:?}");
            // Mended to the NEW fact (b3489): the row `Use trackpad gestures` stands between the Mac's sleep and this row.
            assert_eq!(titles[at[0] - 2..at[0]], ["Keep the Mac awake", "Use trackpad gestures"], "it comes after the rows of the Mac's sleep and of the gestures: {titles:?}");
            let hint = rows[at[0]].detail.as_ref().map(|(words, colour)| (words.to_string(), *colour));
            assert_eq!(hint.as_ref().map(|(words, _)| words.as_str()), Some("Applies the next time Cursio opens."), "the one quiet line under it");
            assert_eq!(hint.map(|(_, colour)| colour), Some(view.theme.text_dim), "in the colour of every hint");
            assert!(rows[at[0]].fit == crate::settings_ui::RowFit::Line && rows[at[0]].flip.is_none(), "a row of one line and a choice, not a switch");
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_row_offers_the_three_words_in_one_line_and_the_one_the_file_says_is_the_one_that_is_chosen(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config { language: Language::Ru, ..Config::default() });
    let boxes = page_down_to(cx, handle, &view, "language-english");
    let body = boxes.at("settings-body");
    // The second word has no Latin letter, so its name is its place (`probe::slug`): `language-1`.
    let (english, russian, auto) = (boxes.at("language-english"), boxes.at("language-1"), boxes.at("language-automatic"));
    assert!(english.y >= body.y && auto.bottom() <= body.bottom(), "the choice is in the page's window once the page is taken down to it: {body:?} {english:?} {auto:?}");
    assert!(english.x < russian.x && russian.x < auto.x, "English, Русский, Automatic, in that order: {english:?} {russian:?} {auto:?}");
    assert!((english.y - russian.y).abs() < 1.0 && (russian.y - auto.y).abs() < 1.0, "in one line: {english:?} {russian:?} {auto:?}");
    assert!(boxes.has("settings-row-display-language"), "the row's title is named for the scripts: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(said(cx, &view).contains("language: ru\n"), "the file says Russian, and the window reads it");

    for (language, word) in [(Language::En, "en"), (Language::Auto, "auto"), (Language::Ru, "ru")] {
        show(cx, handle, &view, language);
        page_down_to(cx, handle, &view, "language-english");
        assert!(said(cx, &view).contains(&format!("language: {word}\n")), "the window reads {word}");
    }
}

#[gpui_kit::test]
fn a_press_picks_that_language_and_writes_nothing_but_its_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config { language: Language::Ru, ..Config::default() });
    let (picked, _listening) = listen(cx, &view);
    page_down_to(cx, handle, &view, "language-english");
    click(cx, handle, "language-english");
    assert_eq!(*picked.borrow(), [Pick::Language(Language::En)]);

    show(cx, handle, &view, Language::En);
    page_down_to(cx, handle, &view, "language-english");
    click(cx, handle, "language-automatic");
    assert_eq!(picked.borrow().last(), Some(&Pick::Language(Language::Auto)));

    show(cx, handle, &view, Language::Auto);
    page_down_to(cx, handle, &view, "language-english");
    click(cx, handle, "language-1");
    assert_eq!(picked.borrow().last(), Some(&Pick::Language(Language::Ru)));
    assert_eq!(picked.borrow().len(), 3, "a press picks once");

    for (language, word) in [(Language::En, "en"), (Language::Ru, "ru"), (Language::Auto, "auto")] {
        assert_eq!(
            Pick::Language(language).changes(),
            [crate::config_edit::Change::Set { table: "", key: "language", value: crate::config_edit::Setting::Text(word.to_string()) }],
            "one key, at the top of the file, and `auto` is written too"
        );
    }
}

#[gpui_kit::test]
fn the_search_finds_the_row_by_what_a_person_types_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    for query in ["language", "english", "russian", "locale"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            });
        })
        .expect("the window is open");
        drawn(cx, handle);
        let found = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(
            found.iter().any(|(page, title, _)| *page == Page::General && *title == "Display language"),
            "{query:?} finds the row, and found {:?}",
            found.iter().map(|(page, title, _)| format!("{}/{title}", page.name())).collect::<Vec<_>>()
        );
    }
}

#[test]
fn the_tip_of_automatic_says_that_it_follows_the_systems_list() {
    // The tip is a line of the row (`page_words`): what the word does where a person has not been told, in the words of the other rows' tips (no full stop, one line of 40 letters at most).
    let tip = crate::settings_ui::page_words::LANGUAGE_AUTO_TIP;
    assert!(tip.contains("system") && tip.contains("list"), "{tip}");
    assert!(tip.chars().count() <= 40 && !tip.ends_with('.'), "{tip}");
}
