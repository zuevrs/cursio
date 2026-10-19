//! What the Settings pages say and where they draw it, as the second audit found it wrong: a row with no line, a card with no
//! heading, a result that does not say its card, a suggestion that does not look pressed, a link that looks like a page. One test
//! for each promise, named for it.

use super::*;

/// The rows of a page as it builds them: the title of each and the line under it (empty when it has none).
fn rows_of(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, page: Page) -> Vec<(&'static str, String)> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.items(page, window, cx)
                .iter()
                .filter_map(|item| match item {
                    Item::Row(row) => Some((row.title, row.detail.as_ref().map(|(text, _)| text.to_string()).unwrap_or_default())),
                    _ => None,
                })
                .collect()
        })
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn the_row_that_presses_return_after_dictation_says_what_it_is_for(cx: &mut TestAppContext) {
    let config = Config::parse("[voice]\nenabled = true\n").expect("valid config");
    let (_guard, handle, view) = settings_window(cx, Page::Dictation, &config);
    let rows = rows_of(cx, handle, &view, Page::Dictation);
    let row = rows.iter().find(|(title, _)| *title == "Press Return after the words").unwrap_or_else(|| panic!("no such row in {rows:?}"));
    assert_eq!(row.1, page_words::SENDS_AT_ONCE, "the row has no line under it");
    // The search says the same line: it reads the table, and the table is kept equal to the page.
    let table = cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.searchable_of(Page::Dictation))).expect("the window is open");
    assert!(
        table.iter().any(|(title, detail, ..)| *title == "Press Return after the words" && detail == page_words::SENDS_AT_ONCE),
        "{table:?}"
    );
}

#[gpui_kit::test]
fn the_folder_that_is_offered_is_a_filled_chip_and_a_press_on_it_names_the_folder(cx: &mut TestAppContext) {
    // The page offers the usual folders that are there: this home has one.
    let home = std::env::temp_dir().join(format!("cursio-roots-offered-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join("Projects")).expect("a folder to offer");
    super::roots::set_test_home(Some(home.clone()));

    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    let chip = boxes.at("root-suggest-0");
    // The box of a chip: a press can be aimed at it (24 points) and it is as wide as its words.
    assert!(chip.h >= 24.0 && chip.w > 40.0, "{chip:?}");
    // It is not the flat word that the audit found: the fill of the suggestion is not the fill of a chip that is not chosen.
    let theme = Theme::new(Appearance::Dark);
    let flat = widgets::chip("flat", "~/Projects", false, theme).style().background.clone();
    assert!(super::roots::suggestion("filled", "~/Projects", theme).style().background != flat, "drawn with nothing under it");

    click(cx, handle, "root-suggest-0");
    assert_eq!(*picked.borrow(), [Pick::AddProjectRoot("~/Projects".to_string())]);

    super::roots::set_test_home(None);
    let _ = std::fs::remove_dir_all(&home);
}

/// How the pages are laid out at this width: the window is made this wide and tall, and drawn.
fn narrow(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32, height: f32) -> Drawn {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(height)));
        window.bounds_changed(cx);
    })
    .expect("the window is open");
    // (The row of pages is brought to the page that is open one frame after it is known where each chip stands.)
    drawn(cx, handle);
    drawn(cx, handle)
}

#[gpui_kit::test]
fn in_a_narrow_window_the_way_to_the_config_file_is_not_in_the_row_of_the_pages(cx: &mut TestAppContext) {
    for width in [640.0, 420.0] {
        let (_guard, handle, _view) = settings_window(cx, Page::Library, &Config::default());
        let boxes = narrow(cx, handle, width, 800.0);
        let chips: Vec<Spot> = Page::ALL.iter().map(|page| boxes.at(&format!("page-{}", page.name()))).collect();
        let (link, body) = (boxes.at("open-config"), boxes.at("settings-body"));
        let lowest = chips.iter().map(|chip| chip.bottom()).fold(0.0, f32::max);
        // It stands under the last row of the pages with a gap, and over the page, at the left edge of the rows above it.
        assert!(link.y >= lowest + 4.0, "{width}: the link {link:?} is in the row of the pages that ends at {lowest}");
        assert!(link.bottom() <= body.y + 0.5, "{width}: the link {link:?} is over the page {body:?}");
        assert!(same(link.x, chips[0].x), "{width}: {link:?} against the first page {:?}", chips[0]);
    }
}
