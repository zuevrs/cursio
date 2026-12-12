//! The choice `Shell icons` of the Appearance page has a fourth word, `Ink` (b3482, `shell_icons = "ink"`, Rex's `Use theme` beside the `Themed` that is his `Use theme accent`, b3173): four words are a chip and a list under it
//! (`controls::SELECT_FROM`, as `Tab icon colour` is), a press on a word of the list picks its word and writes nothing else, the line for a script says the word the file has, the sentence under the title is the one it was, and the
//! search finds the row by the words of the ink.

use super::select::choose;
use super::*;
use crate::config::ShellIcons;

#[gpui_kit::test]
fn the_choice_is_a_chip_and_a_list_of_four_words_and_a_press_on_each_picks_its_word(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = super::agent_list::scrolled_to(cx, handle, &view, "select-shell-icons");
    assert!(boxes.has("select-shell-icons"), "four words are a chip: {:?}", boxes.0.keys().filter(|name| name.contains("shell")).collect::<Vec<_>>());
    click(cx, handle, "select-shell-icons");
    let list = drawn(cx, handle);
    for word in ["drawn", "plain", "themed", "ink"] {
        assert!(list.has(&format!("shell-icons-{word}")), "the list has {word}: {:?}", list.0.keys().filter(|name| name.starts_with("shell-icons")).collect::<Vec<_>>());
    }
    click(cx, handle, "shell-icons-ink");
    choose(cx, handle, "select-shell-icons", "shell-icons-themed");
    choose(cx, handle, "select-shell-icons", "shell-icons-plain");
    choose(cx, handle, "select-shell-icons", "shell-icons-drawn");
    assert_eq!(
        *picked.borrow(),
        [Pick::ShellIcons(ShellIcons::Ink), Pick::ShellIcons(ShellIcons::Themed), Pick::ShellIcons(ShellIcons::Plain), Pick::ShellIcons(ShellIcons::Drawn)],
        "each press says only its own key"
    );
    // What the press on `Ink` writes, read back as the window reads the file.
    let written = crate::config_edit::apply("theme = \"dark\"\n", &Pick::ShellIcons(ShellIcons::Ink).changes()).unwrap();
    assert_eq!(Config::parse(&written).unwrap().shell_icons, ShellIcons::Ink, "{written}");
}

#[gpui_kit::test]
fn the_line_for_a_script_says_the_word_the_file_has_for_each_of_the_four(cx: &mut TestAppContext) {
    for (icons, word) in [(ShellIcons::Drawn, "drawn"), (ShellIcons::Plain, "plain"), (ShellIcons::Themed, "themed"), (ShellIcons::Ink, "ink")] {
        let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &Config { shell_icons: icons, ..Config::default() });
        let line = said(cx, &view);
        assert!(line.contains(&format!("shell icons: {word}\n")), "{word}: {line}");
        assert!(line.contains("tab icon colour: always\n"), "the rule of the colour is not what this row says: {line}");
    }
}

#[gpui_kit::test]
fn the_row_keeps_its_place_and_its_sentence_and_the_search_finds_it_by_the_words_of_the_ink(cx: &mut TestAppContext) {
    // Mended to the NEW fact: `Tab icon color` hangs on `Agent icons` and is drawn only where they are in colour, so the page is opened with them in colour for the row to stand before `Shell icons`.
    let in_colour = Config { agent_icons: crate::config::AgentIcons::Colour, ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &in_colour);
    let rows = cx
        .update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                flat_items(view.items(Page::Appearance, window, cx))
                    .iter()
                    .filter_map(|item| if let Item::Row(row) = item { Some((row.title, row.detail.as_ref().map(|(words, _)| words.to_string()))) } else { None })
                    .collect::<Vec<_>>()
            })
        })
        .expect("the window is open");
    let at = rows.iter().position(|(title, _)| *title == "Shell icons").expect("the page has the row");
    assert_eq!(rows[at - 1].0, "Tab icon color", "it stands after the rule of the colour, where it did");
    assert_eq!(rows[at + 1].0, "File icons", "and before the icons of the files, where it did");
    assert_eq!(rows[at].1.as_deref(), Some("Plain is one prompt for every tab with no agent"), "the sentence is the one it was");
    for query in ["shell icons", "ink", "use theme", "theme text"] {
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
        assert!(found.iter().any(|(page, title, ..)| *page == Page::Appearance && *title == "Shell icons"), "{query:?}: {found:?}");
    }
}
