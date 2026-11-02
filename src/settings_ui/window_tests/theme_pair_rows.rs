//! Settings, Appearance: the rows `Light` and `Dark` under the theme while Auto is chosen (`theme_light`, `theme_dark`; `build104` t1).
//! Each row has Cursio's own look at its head, the looks of its own kind after it, and the looks of the other kind behind a quiet `All`
//! (open by itself while one of them is the choice). A press picks that look for that side and writes nothing else, and Cursio's own takes
//! the key out. A look that was picked takes the rows away: it is fixed whatever the Mac does.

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
    assert_eq!(rows[density..density + 5], ["Density", "Pane style", "Light", "Dark", "Agent icons"], "{rows:?}");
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
fn the_row_of_a_side_has_cursios_own_first_then_its_own_kind_and_the_other_kind_waits_behind_all(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let light = names(cx, handle, "theme-light-");
    assert!(light.contains(&"theme-light-own".to_string()), "{light:?}");
    for id in ["solarized-light", "gruvbox-light", "catppuccin-latte"] {
        assert!(light.contains(&format!("theme-light-{id}")), "{id} fits the row: {light:?}");
    }
    assert!(!light.contains(&"theme-light-light".to_string()), "Cursio's own is the first chip and is not listed twice: {light:?}");
    assert!(!light.contains(&"theme-light-nord".to_string()), "a dark look waits behind All: {light:?}");
    assert!(light.contains(&"theme-light-all".to_string()), "{light:?}");
    let boxes = drawn(cx, handle);
    let (own, first, all) = (boxes.at("theme-light-own"), boxes.at("theme-light-solarized-light"), boxes.at("theme-light-all"));
    assert!(own.x < first.x && same(own.y, first.y), "Cursio's own is at the head: {own:?} {first:?}");
    assert!(all.y >= own.y, "All is last: {all:?}");

    touch(cx, handle, &view, "theme-light-all");
    let light = names(cx, handle, "theme-light-");
    for id in ["nord", "dracula", "tokyo-night", "dark"] {
        assert!(light.contains(&format!("theme-light-{id}")), "{id} is offered under All: {light:?}");
    }
    assert!(said(cx, &view).contains("advanced open: theme-light-all"), "the row says that it is open: {}", said(cx, &view));
    touch(cx, handle, &view, "theme-light-all");
    assert!(!names(cx, handle, "theme-light-").contains(&"theme-light-nord".to_string()), "and shuts again");
    let dark = names(cx, handle, "theme-dark-");
    assert!(dark.contains(&"theme-dark-nord".to_string()) && !dark.contains(&"theme-dark-solarized-light".to_string()), "the dark row is its own: {dark:?}");
}

#[gpui_kit::test]
fn a_press_picks_that_look_for_that_side_and_nothing_else_and_cursios_own_takes_the_key_out(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "theme-dark-nord");
    touch(cx, handle, &view, "theme-light-solarized-light");
    touch(cx, handle, &view, "theme-light-own");
    assert_eq!(
        *picked.borrow(),
        [
            Pick::ThemeDark(ThemeChoice::Scheme("nord")),
            Pick::ThemeLight(ThemeChoice::Scheme("solarized-light")),
            Pick::ThemeLight(ThemeChoice::Auto)
        ],
        "one pick for each press, each for its own side"
    );
    // What the file says is what is chosen: the chip is lit, and says so to a script as the page's own line.
    let said_now = |cx: &mut TestAppContext| said(cx, &view);
    assert!(said_now(cx).contains("theme pair: light auto, dark auto\n"), "nothing is written by a press alone: {}", said_now(cx));
    show(cx, handle, &view, &Config::parse("theme_light = \"gruvbox-light\"\ntheme_dark = \"nord\"\n").unwrap(), ThemeChoice::Auto);
    assert!(said_now(cx).contains("theme pair: light gruvbox-light, dark nord\n"), "{}", said_now(cx));
}

#[gpui_kit::test]
fn a_side_with_a_look_of_the_other_kind_chosen_shows_the_others_open_and_has_no_all_to_shut_them(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    show(cx, handle, &view, &Config::parse("theme_light = \"nord\"\n").unwrap(), ThemeChoice::Auto);
    let light = names(cx, handle, "theme-light-");
    assert!(light.contains(&"theme-light-nord".to_string()), "what is chosen is in sight: {light:?}");
    assert!(!light.contains(&"theme-light-all".to_string()), "and cannot be hidden: {light:?}");
    let dark = names(cx, handle, "theme-dark-");
    assert!(dark.contains(&"theme-dark-all".to_string()) && !dark.contains(&"theme-dark-solarized-light".to_string()), "the other row is as it was: {dark:?}");
}

#[test]
fn one_chip_is_chosen_whatever_the_file_says_and_a_look_that_is_gone_leaves_cursios_own_chosen() {
    use super::super::theme_pair::choices;
    let chosen = |side: ThemeChoice| -> Vec<&'static str> {
        choices(Appearance::Dark, side, true).chips.iter().filter(|choice| choice.chosen).map(|choice| choice.id).collect()
    };
    assert_eq!(chosen(ThemeChoice::Auto), ["own"]);
    assert_eq!(chosen(ThemeChoice::Dark), ["own"], "Cursio's own, said in its word, is the same chip");
    assert_eq!(chosen(ThemeChoice::from_word("nord")), ["nord"]);
    assert_eq!(chosen(ThemeChoice::from_word("solarized-light")), ["solarized-light"], "a look of the other kind is still one chip chosen");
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
