//! Settings, Appearance: the block `Color schemes`, Rex Beta's two rows of looks. A heading and a strip of cards for each mode, `Light Mode` over `Dark Mode`, each strip with the looks of its own mode only;
//! the heading of the mode that the window is in says `Active` and the look it wears; `+ New` at the right of a heading starts a look of that mode. The row `Color scheme` with its dots and its popup and
//! the rows `Light` and `Dark` under Auto (`build104` t1, `build170_settings_pages_calm` p1) are gone: the block says what they said, with the same three keys of the file (`theme`, `theme_light`,
//! `theme_dark`), and a press on a card of the strip of a mode sets that mode's own look and does not turn the window into that mode.

use super::cursor_rows::into_view;
use super::*;
use super::super::theme_carousel::{cards, label};
use super::super::theme_pair::{MODES, Wears, mode_word};
use crate::theme::schemes;

/// A file that says nothing about the looks.
const NOTHING_SAID: Wears = Wears { theme: ThemeChoice::Auto, light: ThemeChoice::Auto, dark: ThemeChoice::Auto };

/// The window told what the file says and which look the window wears now (the shell does it after it has worn a pick).
fn show(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, config: &Config, choice: ThemeChoice) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(config, choice, cx))).expect("the window is open");
    drawn(cx, handle);
}

/// The words that the page's dump says the heading of a mode has.
fn heading(cx: &mut TestAppContext, view: &Entity<SettingsView>, mode: Appearance) -> String {
    let said = said(cx, view);
    let prefix = format!("theme heading {}: ", mode_word(mode));
    said.lines().find_map(|line| line.trim().strip_prefix(prefix.as_str()).map(str::to_string)).expect("the window says what the heading says")
}

/// The name that a script clicks a card by.
fn card_name(label: &str) -> String {
    format!("look-{}", crate::probe::slug(label, String::new))
}

/// The page's items, as the list of the page is built.
fn items(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<Item> {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| flat_items(view.items(Page::Appearance, window, cx)))).expect("the window is open")
}

#[gpui_kit::test]
fn the_block_is_a_heading_and_a_strip_for_each_mode_light_over_dark_and_the_rows_it_took_the_place_of_are_gone(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let boxes = into_view(cx, handle, &view, "theme-carousel-dark");
    let order = ["settings-header-light-mode", "theme-carousel-light", "settings-header-dark-mode", "theme-carousel-dark"];
    let ys: Vec<f32> = order.iter().map(|name| boxes.at(name).y).collect();
    assert!(ys.windows(2).all(|pair| pair[0] < pair[1]), "Light Mode, its strip, Dark Mode, its strip, one under the other: {ys:?}");
    // The popups, the dots and the rows of the sides were three places that said one choice: none of them is drawn, and the picture cards of the theme above are.
    let gone: Vec<&String> = boxes.0.keys().filter(|name| name.starts_with("select-scheme") || name.starts_with("scheme-light") || name.starts_with("scheme-dark")).collect();
    assert!(gone.is_empty() && !boxes.has("theme-picker") && !boxes.has("settings-scheme"), "{gone:?}");
    assert!(!boxes.0.keys().any(|name| name == "settings-row-light" || name == "settings-row-dark"), "no row `Light` or `Dark` stands under the theme");
    for name in ["theme-dark", "theme-light", "theme-auto"] {
        assert!(boxes.has(name), "the row `Theme` is still there: {name}");
    }
}

#[gpui_kit::test]
fn the_block_stands_after_the_last_row_of_the_look_and_before_the_list_of_own_looks_and_the_import(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let page = items(cx, handle, &view);
    let at = |wanted: &dyn Fn(&Item) -> bool, what: &str| page.iter().position(wanted).unwrap_or_else(|| panic!("{what} is on the page"));
    let pane_head = at(&|item| matches!(item, Item::Row(row) if row.title == "Pane head"), "the row `Pane head`");
    let block = at(&|item| matches!(item, Item::Block { label, .. } if *label == "Color schemes"), "the block `Color schemes`");
    let import = at(&|item| matches!(item, Item::Heading(heading) if *heading == "Import"), "the heading `Import`");
    assert!(pane_head < block && block < import, "{pane_head} < {block} < {import}");
    assert_eq!(page.iter().filter(|item| matches!(item, Item::Block { label, .. } if *label == "Color schemes")).count(), 1, "the block is on the page once");
    // Nothing the scripts of the suite click without scrolling has moved down: the rows before the block are the first rows of the page, the theme's and the tabs'.
    // MENDED to the new fact (his A1163d): the second of them is `Tab position`, the one row that says where the tabs stand, which took the place of the row `Tabs`.
    let titles: Vec<&str> = page.iter().filter_map(|item| if let Item::Row(row) = item { Some(row.title) } else { None }).collect();
    assert_eq!(titles[..2], ["Theme", "Tab position"], "{titles:?}");
    assert!(!titles.contains(&"Color scheme") && !titles.contains(&"Light") && !titles.contains(&"Dark"), "{titles:?}");
}

#[gpui_kit::test]
fn each_heading_has_its_new_at_the_right_on_its_own_line_and_a_press_on_it_asks_for_a_look_of_that_mode(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let heard = Rc::new(RefCell::new(Vec::<Appearance>::new()));
    let told = heard.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &SettingsEvent, _| {
            if let SettingsEvent::NewLook(mode) = event {
                told.borrow_mut().push(*mode);
            }
        })
    });
    for mode in MODES {
        let boxes = into_view(cx, handle, &view, &format!("new-look-{}", mode_word(mode)));
        let (words, new) = (boxes.at(&format!("settings-header-{}-mode", mode_word(mode))), boxes.at(&format!("new-look-{}", mode_word(mode))));
        let card = boxes.at(&format!("theme-modes-card-{}", mode_word(mode)));
        assert!(new.x >= words.right() - 1.0, "{mode:?}: `+ New` {new:?} is at the right of the words {words:?}");
        assert!(new.right() <= card.right() + 1.0, "{mode:?}: `+ New` {new:?} does not stand beyond the card {card:?} under it");
        assert!(new.y < card.y && words.y < card.y, "{mode:?}: the heading is over its card");
        assert!(same(new.middle(), words.middle()) || (new.middle() - words.middle()).abs() <= 6.0, "{mode:?}: `+ New` {new:?} is on the line of the words {words:?}");
        click(cx, handle, &format!("new-look-{}", mode_word(mode)));
    }
    assert_eq!(*heard.borrow(), [Appearance::Light, Appearance::Dark], "each press asks for the look of its own mode, and nothing else is asked");
}

#[gpui_kit::test]
fn only_the_heading_of_the_mode_the_window_is_in_says_active_and_the_look_it_wears(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    // With Auto the Mac says which mode is the window's.
    let system = cx.update(|cx| crate::workspace::theme_pair::system_appearance(cx));
    for mode in MODES {
        let words = heading(cx, &view, mode);
        assert_eq!(words.contains("Active"), mode == system, "Auto follows the Mac, which is {system:?}: {mode:?} says {words:?}");
    }
    let own = |mode| label(schemes::default_for(mode));
    let (dark_look, light_look) = (cards(Appearance::Dark, NOTHING_SAID)[1].scheme, cards(Appearance::Light, NOTHING_SAID)[1].scheme);
    // A look worn for good puts the window in its own mode, whatever the Mac says, and the heading names it.
    show(cx, handle, &view, &Config::default(), ThemeChoice::Scheme(dark_look.id));
    assert_eq!(heading(cx, &view, Appearance::Dark), format!("Dark Mode \u{2014} Active \u{b7} {}", label(dark_look)));
    assert_eq!(heading(cx, &view, Appearance::Light), "Light Mode");
    show(cx, handle, &view, &Config::default(), ThemeChoice::Light);
    assert_eq!(heading(cx, &view, Appearance::Light), format!("Light Mode \u{2014} Active \u{b7} {}", own(Appearance::Light)));
    assert_eq!(heading(cx, &view, Appearance::Dark), "Dark Mode");
    // With Auto and a look kept for a side, the heading of the mode the Mac is in names what that side wears.
    let kept = Config { theme_light: ThemeChoice::Scheme(light_look.id), theme_dark: ThemeChoice::Scheme(dark_look.id), ..Config::default() };
    show(cx, handle, &view, &kept, ThemeChoice::Auto);
    let (active, other) = if system == Appearance::Dark { (Appearance::Dark, Appearance::Light) } else { (Appearance::Light, Appearance::Dark) };
    let worn = if active == Appearance::Dark { label(dark_look) } else { label(light_look) };
    assert!(heading(cx, &view, active).ends_with(worn), "{}", heading(cx, &view, active));
    assert!(!heading(cx, &view, other).contains("Active"), "{}", heading(cx, &view, other));
}

#[gpui_kit::test]
fn a_press_on_a_card_writes_its_own_modes_side_and_does_not_turn_the_window_to_that_mode(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    // The cards on the first page of each strip: the second and the third of it (the first is Cursio's own look of the mode).
    let (light, dark) = (cards(Appearance::Light, NOTHING_SAID), cards(Appearance::Dark, NOTHING_SAID));
    for (card, strip) in [(&light[1], "theme-carousel-light"), (&dark[1], "theme-carousel-dark")] {
        into_view(cx, handle, &view, strip);
        click(cx, handle, &card_name(card.label));
    }
    assert_eq!(
        *picked.borrow(),
        [Pick::ThemeLight(ThemeChoice::Scheme(light[1].scheme.id)), Pick::ThemeDark(ThemeChoice::Scheme(dark[1].scheme.id))],
        "with Auto chosen a card sets the side of its strip, and the theme is not touched"
    );
    // Cursio's own look of a side is no word at all: a press on it takes the key out.
    let kept = Config { theme_light: ThemeChoice::Scheme(light[1].scheme.id), theme_dark: ThemeChoice::Scheme(dark[1].scheme.id), ..Config::default() };
    show(cx, handle, &view, &kept, ThemeChoice::Auto);
    picked.borrow_mut().clear();
    for (card, strip) in [(&light[0], "theme-carousel-light"), (&dark[0], "theme-carousel-dark")] {
        into_view(cx, handle, &view, strip);
        click(cx, handle, &card_name(card.label));
    }
    assert_eq!(*picked.borrow(), [Pick::ThemeLight(ThemeChoice::Auto), Pick::ThemeDark(ThemeChoice::Auto)]);
    // With a look worn for good, a card of ITS mode's strip picks that look, as a card of the theme does, and a card of the other strip sets that other side only.
    show(cx, handle, &view, &Config::default(), ThemeChoice::Scheme(dark[1].scheme.id));
    picked.borrow_mut().clear();
    into_view(cx, handle, &view, "theme-carousel-dark");
    click(cx, handle, &card_name(dark[2].label));
    into_view(cx, handle, &view, "theme-carousel-light");
    click(cx, handle, &card_name(light[2].label));
    assert_eq!(
        *picked.borrow(),
        [Pick::Theme(ThemeChoice::Scheme(dark[2].scheme.id)), Pick::ThemeLight(ThemeChoice::Scheme(light[2].scheme.id))],
        "the strip of the mode the window is in changes the look, the other strip keeps its own side"
    );
}

#[gpui_kit::test]
fn the_card_that_is_lit_on_a_strip_is_what_its_mode_wears_and_nothing_on_a_strip_whose_side_holds_a_look_of_the_other_kind(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let lit_ids = |cx: &mut TestAppContext| -> (String, String) {
        let said = said(cx, &view);
        let find = |mode: Appearance| -> String {
            let prefix = format!("theme carousel {}:", mode_word(mode));
            let line = said.lines().find(|line| line.trim().starts_with(&prefix)).expect("a line for the strip").to_string();
            line.split("in use ").nth(1).and_then(|rest| rest.split(',').next()).unwrap_or("").to_string()
        };
        (find(Appearance::Light), find(Appearance::Dark))
    };
    assert_eq!(lit_ids(cx), ("light".to_string(), "dark".to_string()), "the file says nothing: Cursio's own look of each mode");
    let kept = Config { theme_light: ThemeChoice::from_word("gruvbox-light"), theme_dark: ThemeChoice::from_word("nord"), ..Config::default() };
    show(cx, handle, &view, &kept, ThemeChoice::Auto);
    assert_eq!(lit_ids(cx), ("gruvbox-light".to_string(), "nord".to_string()), "each strip is the choice of its own side");
    // A file written by hand: a dark look for the light side. No card of the Light strip is lit, and the dump says so.
    let by_hand = Config { theme_light: ThemeChoice::from_word("nord"), ..Config::default() };
    show(cx, handle, &view, &by_hand, ThemeChoice::Auto);
    assert_eq!(lit_ids(cx).0, "none");
    let boxes = into_view(cx, handle, &view, "theme-carousel-light");
    assert!(boxes.has("theme-carousel-light"), "and the strip is still there to choose from");
    let own = cards(Appearance::Light, Wears { theme: ThemeChoice::Auto, light: ThemeChoice::from_word("nord"), dark: ThemeChoice::Auto });
    assert!(own.iter().all(|card| !card.chosen) && own.len() > 3, "{}", own.len());
}

#[gpui_kit::test]
fn the_search_lists_the_block_once_and_the_row_it_took_the_place_of_is_no_hit(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_search("scheme", window, cx))).expect("the window is open");
    drawn(cx, handle);
    let hits = cx.update(|cx| view.read(cx).results_shown.clone());
    let titles: Vec<&str> = hits.iter().map(|(_, title, _)| *title).collect();
    assert_eq!(titles.iter().filter(|title| **title == "Color schemes").count(), 1, "{titles:?}");
    assert!(!titles.contains(&"Color scheme"), "the old row is not a hit: {titles:?}");
}
