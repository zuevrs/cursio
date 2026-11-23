//! Settings, Appearance: the rows `Light` and `Dark` under the theme while Auto is chosen (`theme_light`, `theme_dark`; `build104` t1; ONE select for each
//! row since `build170_settings_pages_calm` p1, where each look was a chip before). The list of a side has Cursio's own look at its head, the looks of its
//! own kind after it and the looks of the other kind last; the chip says the look that is worn and the list ticks it. A look taken from the list picks that
//! look for that side and writes nothing else (`appearance_calm.rs` presses them), and Cursio's own takes the key out. A look that was picked takes the
//! rows away: it is fixed whatever the Mac does.

use super::keyboard_page::touch;
use super::*;

fn show(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, config: &Config, choice: ThemeChoice) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(config, choice, cx))).expect("the window is open");
    drawn(cx, handle);
}

fn titles(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<&'static str> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.items(Page::Appearance, window, cx).iter().filter_map(|item| if let Item::Row(row) = item { Some(row.title) } else { None }).collect()
        })
    })
    .expect("the window is open")
}

fn names(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str) -> Vec<String> {
    drawn(cx, handle).0.into_keys().filter(|name| name.starts_with(prefix)).collect()
}

#[gpui_kit::test]
fn with_auto_chosen_the_two_rows_stand_after_density_and_a_look_that_was_picked_takes_them_away(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let rows = titles(cx, handle, &view);
    let density = rows.iter().position(|title| *title == "Density").expect("the page has Density");
    // The row `Pane style` (build104 t7) stands between Density and the two rows: a new fact, so this line says it and is not loosened.
    // MENDED again to the new fact (the row `Interface font`, `ui_font`, his font of the window): it is the last row of that card, after Pane style and before the two rows.
    assert_eq!(rows[density..density + 6], ["Density", "Pane style", "Interface font", "Light", "Dark", "Agent icons"], "{rows:?}");
    // Nothing that a script clicks without scrolling in a window 700 high moved: the rows are below the controls of the first screen.
    // The switch `Translucent window` stood third, and was `Interface style` for a while (build119 t1); since t3 that row is two tall cards (a picture
    // of each style) and stands at the END of the page under its own heading `Window style`, as `Pane style` stands, so the first screen has the rows
    // it had before the glass was a choice of two looks: a new fact, said here and not loosened.
    assert_eq!(rows[..3], ["Theme", "Color scheme", "Tabs"], "{rows:?}");
    show(cx, handle, &view, &Config::default(), ThemeChoice::from_word("nord"));
    let rows = titles(cx, handle, &view);
    assert!(!rows.contains(&"Light") && !rows.contains(&"Dark"), "a look that was picked is fixed, so the sides have no rows: {rows:?}");
    show(cx, handle, &view, &Config::default(), ThemeChoice::Dark);
    assert!(!titles(cx, handle, &view).contains(&"Light"), "dark, fixed, is no pair either");
}

#[gpui_kit::test]
fn the_list_of_a_side_has_cursios_own_first_then_its_own_kind_and_then_the_other_kind(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    // At rest a row is its chip: no look of the list is drawn.
    assert!(names(cx, handle, "scheme-light-").is_empty() && names(cx, handle, "scheme-dark-").is_empty(), "the lists are shut at rest");
    let order_of = |boxes: &Drawn, side: &str, looks: &[&str]| -> Vec<f32> { looks.iter().map(|id| boxes.at(&format!("scheme-{side}-{id}")).y).collect() };

    touch(cx, handle, &view, "select-scheme-light");
    let boxes = drawn(cx, handle);
    let ys = order_of(&boxes, "light", &["cursio-light", "solarized-light", "gruvbox-light", "catppuccin-latte", "cursio-dark", "solarized-dark", "nord"]);
    assert!(ys.windows(2).all(|pair| pair[0] < pair[1]), "Cursio's own light look, the light looks, then the dark ones: {ys:?}");
    // What is worn is the one ticked, and it is the first row: Cursio's own look, which is what the file says when it says nothing.
    let (own, tick) = (boxes.at("scheme-light-cursio-light"), boxes.at("select-scheme-light-tick"));
    assert!(tick.y >= own.y - 1.0 && tick.bottom() <= own.bottom() + 1.0, "the tick {tick:?} is on the row of Cursio's own look {own:?}");

    // A press outside the list puts it away, and the other side's list is its own.
    touch(cx, handle, &view, "select-scheme-light");
    assert!(names(cx, handle, "scheme-light-").is_empty(), "the list is put away by a press beside it");
    touch(cx, handle, &view, "select-scheme-dark");
    let boxes = drawn(cx, handle);
    let ys = order_of(&boxes, "dark", &["cursio-dark", "solarized-dark", "nord", "dracula", "cursio-light", "solarized-light"]);
    assert!(ys.windows(2).all(|pair| pair[0] < pair[1]), "Cursio's own dark look, the dark looks, then the light ones: {ys:?}");
}

#[gpui_kit::test]
fn what_the_file_says_is_what_is_chosen_and_a_press_alone_writes_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let said_now = |cx: &mut TestAppContext| said(cx, &view);
    assert!(said_now(cx).contains("theme pair: light auto, dark auto\n"), "nothing is written by opening a list: {}", said_now(cx));
    show(cx, handle, &view, &Config::parse("theme_light = \"gruvbox-light\"\ntheme_dark = \"nord\"\n").unwrap(), ThemeChoice::Auto);
    assert!(said_now(cx).contains("theme pair: light gruvbox-light, dark nord\n"), "{}", said_now(cx));
}

#[gpui_kit::test]
fn a_side_with_a_look_of_the_other_kind_chosen_has_it_ticked_in_its_list(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    show(cx, handle, &view, &Config::parse("theme_light = \"nord\"\n").unwrap(), ThemeChoice::Auto);
    touch(cx, handle, &view, "select-scheme-light");
    let boxes = drawn(cx, handle);
    let (nord, tick) = (boxes.at("scheme-light-nord"), boxes.at("select-scheme-light-tick"));
    assert!(tick.y >= nord.y - 1.0 && tick.bottom() <= nord.bottom() + 1.0, "what is chosen is the ticked row, though it is of the other kind: {nord:?} {tick:?}");
    let own = boxes.at("scheme-light-cursio-light");
    assert!(tick.y >= own.bottom() - 1.0, "Cursio's own look, first in the list, is not the one ticked: {own:?} {tick:?}");
}

#[test]
fn one_row_of_the_list_is_chosen_whatever_the_file_says_and_a_look_that_is_gone_leaves_cursios_own_chosen() {
    use super::super::theme_pair::choices;
    let chosen = |side: ThemeChoice| -> Vec<&'static str> { choices(Appearance::Dark, side).iter().filter(|choice| choice.chosen).map(|choice| choice.id()).collect() };
    assert_eq!(chosen(ThemeChoice::Auto), ["own"]);
    assert_eq!(chosen(ThemeChoice::Dark), ["own"], "Cursio's own, said in its word, is the same row");
    assert_eq!(chosen(ThemeChoice::from_word("nord")), ["nord"]);
    assert_eq!(chosen(ThemeChoice::from_word("solarized-light")), ["solarized-light"], "a look of the other kind is still one row chosen");
    assert_eq!(chosen(ThemeChoice::from_word("imported-ghostty-gone-for-good")), ["own"], "its file is gone, so Cursio's own is what is worn");
}

#[gpui_kit::test]
fn the_search_finds_the_rows_by_what_a_person_types_for_them_and_not_while_a_look_is_picked(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["while your mac is light", "light look", "while the system is dark"] {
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
            found.iter().any(|(page, title, _)| *page == Page::Appearance && (*title == "Light" || *title == "Dark")),
            "{query:?} finds a side: {:?}",
            found.iter().map(|(page, title, _)| format!("{}/{title}", page.name())).collect::<Vec<_>>()
        );
    }
}
