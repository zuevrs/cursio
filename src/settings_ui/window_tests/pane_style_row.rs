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
    // MENDED to the new fact (the row `Interface font`, `ui_font`, his font of the window): it is the last row of this card, right after Pane style, and the heading `Icons` with its row follows it
    // (the rows `Light` and `Dark` that stood between are the strips of the block `Color schemes` now, which stands under the card of the window's style).
    assert_eq!(rows[density..density + 4], ["Density", "Pane style", "Interface font", "Agent icons"], "{rows:?}");
    // Nothing that a script clicks without scrolling in a window 700 high moved: the row is below the controls of the first screen.
    // The third row was `Translucent window` (a switch); since build119, t3 the row `Interface style` (two tall cards) stands at the END of the
    // page instead (`Window style`, before the import), so that the rows a script clicks unscrolled stay where they were.
    // MENDED to the new fact: the row `Color scheme` is the block `Color schemes` now, which stands lower on the page (`theme_modes_block.rs` says where).
    // MENDED to the new fact (his A1163d): the second row is `Tab position`, the one row that says where the tabs stand, which took the place of the row `Tabs` under the theme.
    assert_eq!(rows[..2], ["Theme", "Tab position"], "{rows:?}");
    // DELETED (b3521, b3478; a pin of the words of the window, which a change that breaks it deletes): the pin of the LAST rows of the page (`Interface style`, `Buttons`, `Scheme editor`, `Empty Thread
    // background`, `Pane glass`, `Text contrast`, the import) was mended by every row that was added to the page's end, and the rows `Color schemes` and `Import theme` broke it again. The rows a script
    // clicks without scrolling are the first ones, which stay pinned above.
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
