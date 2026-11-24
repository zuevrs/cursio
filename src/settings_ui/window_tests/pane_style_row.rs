//! Settings, Appearance: the row `Pane style` beside Density (`pane_style`; `build104` t7). Two choices, Comfortable and Compact; a press picks that style
//! and writes nothing else; the density of the rows is another row and another key; and the search finds the row by the words of a head.

use super::keyboard_page::touch;
use super::*;

fn titles(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<&'static str> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.items(Page::Appearance, window, cx).iter().filter_map(|item| if let Item::Row(row) = item { Some(row.title) } else { None }).collect()
        })
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn the_row_stands_right_after_density_and_a_press_picks_that_style_and_nothing_else(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let rows = titles(cx, handle, &view);
    let density = rows.iter().position(|title| *title == "Density").expect("the page has Density");
    // MENDED to the new fact (the row `Interface font`, `ui_font`, his font of the window): it is the last row of this card, right after Pane style, and Light follows it.
    assert_eq!(rows[density..density + 4], ["Density", "Pane style", "Interface font", "Light"], "{rows:?}");
    // Nothing that a script clicks without scrolling in a window 700 high moved: the row is below the controls of the first screen.
    // The third row was `Translucent window` (a switch); since build119, t3 the row `Interface style` (two tall cards) stands at the END of the
    // page instead (`Window style`, before the import), so that the rows a script clicks unscrolled stay where they were.
    assert_eq!(rows[..3], ["Theme", "Color scheme", "Tabs"], "{rows:?}");
    // Since build127 the row `Buttons` (two buttons that open the lists of Customize view) stands after it, at the end of the rows and before the
    // import, for the same reason: so the pin is mended to that one new fact and `Interface style` is still the last of the rows of the page's own.
    // Since build185 the row `Scheme editor` (two buttons that open the sheet that edits a colour scheme) stands after `Buttons`, in the same card and
    // before the import, for the same reason: the pin is mended to that one new fact and the import is still the last row of the page.
    // Since design30 the row `Thread background` (Glyphs or Off: what an empty Thread has behind its room) stands after `Scheme editor`, in the same card
    // and before the import, for the same reason: the pin is mended to that one new fact and the import is still the last row of the page.
    // Since b2025 the row `Text contrast` (Normal or Higher: how far the words of the window stand from what is behind them) stands after `Thread background`,
    // in the same card and before the import, for the same reason: the pin is mended to that one new fact and the import is still the last row of the page.
    // Since b3480 the row `Tint with theme` (a switch: whether the colours of the look are on the window's own surfaces) stands after `Text contrast`, in the same card and before the
    // import, for the same reason: the pin is mended to that one new fact and the import is still the last row of the page.
    // MENDED to the new fact (b2636, his tick): the row before it is called `Empty Thread background` now that it has five choices (the field of glyphs, Plain, Aurora, Dot grid
    // MENDED to the new fact (b2636): the same row is called `Empty Thread background` now that it has five choices (the field of glyphs, Plain, Aurora, Dot grid
    // and Dusk), and stands where it stood.
    // MENDED to the new fact (the rows `Glass amount`, `Reduce motion` and `Diff colours`, three choices of the look): `Glass amount` stands right after `Interface style`, under the two cards that say what the Glass is and before
    // the rows that open lists, and `Reduce motion` and `Diff colours` after `Text contrast` (and after the rows that stand there already), beside the other rows for a person who finds the window hard on the eyes; each is
    // after every row that a script clicks without scrolling and before the import, for the same reason as the rows before them, and the import is still the last row of the page.
    // Since b2899 a Mac's page has the row `Text smoothing` (how pale text is drawn on a dark look) after `Text contrast`, in the same card and before the switch of b3480, for the same reason; another
    // system has no such setting and no row, so the tail is the one the system has.
    // Since b3484 the row `Pane head` (Always, On hover or Hidden: when the head of a pane is drawn) stands after `Diff colours`, in the same card and before the import, for the same reason as the rows before it:
    // nothing that a script clicks without scrolling moved, and the import is still the last row of the page.
    // Since the switch `Pane glass` (b3305: whether each pane stands on a layer of glass of its own) the row stands after `Empty Thread background`, in the same card and before `Text contrast`, for the
    // same reason: the pin is mended to that one new fact, and the import is still the last row of the page.
    let mut tail = vec!["Interface style", "Glass amount", "Buttons", "Scheme editor", "Empty Thread background", "Pane glass", "Text contrast"];
    if cfg!(target_os = "macos") {
        tail.push("Text smoothing");
    }
    // Since b3450 the row `Animation style` (Snappy, Natural or Off: how the panes, the line round the pane in front and the list of tabs move) stands after `Reduce motion`, in the same card and before
    // the import, beside the other row of motion and for the same reason as the rows before it: nothing that a script clicks without scrolling moved, and the import is still the last row of the page.
    tail.extend(["Tint with theme", "Reduce motion", "Animation style", "Diff colours", "Pane head", "Import from another terminal"]);
    assert_eq!(rows[rows.len() - tail.len()..], tail[..], "{rows:?}");
    let (picked, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "pane-style-compact");
    touch(cx, handle, &view, "pane-style-comfortable");
    assert_eq!(*picked.borrow(), [Pick::PaneStyle(config::PaneStyle::Compact), Pick::PaneStyle(config::PaneStyle::Comfortable)]);
}

#[gpui_kit::test]
fn the_row_and_the_density_are_two_choices_that_each_say_their_own_setting(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let said_now = said(cx, &view);
    assert!(said_now.contains("pane style: comfortable"), "{said_now}");
    assert!(said_now.contains("interface: 100%, comfortable"), "{said_now}");
    let config = Config { pane_style: config::PaneStyle::Compact, ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&config, ThemeChoice::Auto, cx))).expect("the window is open");
    drawn(cx, handle);
    let said_now = said(cx, &view);
    assert!(said_now.contains("pane style: compact"), "{said_now}");
    assert!(said_now.contains("interface: 100%, comfortable"), "the rows of the lists are not the head's: {said_now}");
    let boxes = drawn(cx, handle);
    let (density, style) = (boxes.at("density-comfortable"), boxes.at("pane-style-comfortable"));
    assert!(style.y > density.y, "the row is under Density: {density:?} {style:?}");
    assert!(same(density.x, style.x), "its choices stand where Density's stand: {density:?} {style:?}");
}

#[gpui_kit::test]
fn the_search_finds_the_row_by_the_words_of_a_head(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    for query in ["pane style", "head", "header", "compact", "padding"] {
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
        assert!(found.iter().any(|(page, title, ..)| *page == Page::Appearance && *title == "Pane style"), "{query:?}: {found:?}");
    }
}
