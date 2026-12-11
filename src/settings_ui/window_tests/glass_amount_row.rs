//! Settings, Appearance: the row `Glass amount` under the two cards of `Interface style`: a step down, a step up and the number between them, `0` being the Glass as it was. A press on an arrow picks
//! the next step and writes nothing else, the file then says how far the glass goes (`Strength::moved`), the readout says the number, an arrow stops at the end of the steps, and the search finds the row.

use super::keyboard_page::touch;
use super::*;
use crate::config::GlassAmount;

#[gpui_kit::test]
fn a_press_on_an_arrow_picks_the_next_step_and_the_file_it_writes_moves_the_glass_that_way(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let boxes = drawn(cx, handle);
    for name in ["glass-amount-down", "glass-amount-up", "settings-row-glass-amount"] {
        assert!(boxes.has(name), "{name} is on the Appearance page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("glass")).collect::<Vec<_>>());
    }
    let (picked, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "glass-amount-up");
    touch(cx, handle, &view, "glass-amount-down");
    assert_eq!(*picked.borrow(), [Pick::GlassAmount(1), Pick::GlassAmount(-1)], "an arrow picks the step it goes to and nothing else");
    // What the file says after a press, read back as the window reads it, and the glass that the window is then asked for.
    let theme = crate::theme::Theme::from_scheme(crate::theme::schemes::default_for(crate::theme::Appearance::Dark));
    let kept = |amount: GlassAmount| theme.glassy_with(crate::glass_style::strength().moved(amount.0)).card.a;
    let none = kept(GlassAmount(0));
    for (pick, more_through) in [(Pick::GlassAmount(1), true), (Pick::GlassAmount(-1), false)] {
        let written = crate::config_edit::apply("theme = \"dark\"\n", &pick.changes()).unwrap();
        assert!(written.contains("theme = \"dark\""), "what the file had is as it was: {written}");
        let read = Config::parse(&written).unwrap().glass_amount;
        assert_ne!(read, GlassAmount(0), "{written}");
        assert_eq!(kept(read) < none, more_through, "{pick:?}: a step up keeps less of the pane and a step down more");
    }
}

#[gpui_kit::test]
fn an_arrow_at_the_end_of_the_steps_picks_nothing_and_the_other_one_goes_back(cx: &mut TestAppContext) {
    for (end, back) in [(GlassAmount::MOST, GlassAmount::MOST - 1), (GlassAmount::LEAST, GlassAmount::LEAST + 1)] {
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config { glass_amount: GlassAmount(end), ..Config::default() });
        let (picked, _listening) = listen(cx, &view);
        touch(cx, handle, &view, "glass-amount-up");
        touch(cx, handle, &view, "glass-amount-down");
        assert_eq!(*picked.borrow(), [Pick::GlassAmount(back)], "at {end} only the arrow that goes back picks");
    }
}

#[gpui_kit::test]
fn the_readout_says_the_number_the_file_has(cx: &mut TestAppContext) {
    for steps in [0, 3, -2] {
        let amount = GlassAmount(steps);
        let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &Config { glass_amount: amount, ..Config::default() });
        assert!(said(cx, &view).contains(&format!("glass amount: {}\n", amount.shown())), "{steps}: {}", said(cx, &view));
        // The other rows of the page say what they said.
        assert!(said(cx, &view).contains("text contrast: normal"), "{}", said(cx, &view));
    }
}

#[gpui_kit::test]
fn the_row_stands_under_the_two_cards_of_the_style_and_not_at_the_top(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| flat_items(view.items(Page::Appearance, window, cx)))).expect("the window is open");
    let at = |title: &str| items.iter().position(|item| matches!(item, Item::Row(row) if row.title == title)).unwrap_or_else(|| panic!("{title} is a row of the page"));
    // MENDED to the new fact (the calm Appearance page, rule 8): the style's cards stand in the first card and the row is one of those behind `More`, so it is no longer the next one after them; the pin of
    // the row that comes right after is deleted (a pin of look) and it is held that the row comes after the cards.
    assert!(at("Glass amount") > at("Interface style"), "the row is under the style's cards");
    assert!(at("Glass amount") > 3, "it is a row of the group `Window style` and not one of the first ones");
}

#[gpui_kit::test]
fn the_search_finds_the_row_by_what_a_person_who_wants_the_glass_clearer_or_more_solid_would_type(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    for query in ["glass amount", "transparency", "translucent", "see through", "blur", "opacity"] {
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
        assert!(found.iter().any(|(page, title, ..)| *page == Page::Appearance && *title == "Glass amount"), "{query:?}: {found:?}");
    }
}
