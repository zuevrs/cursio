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
pub(super) fn narrow(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32, height: f32) -> Drawn {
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

/// What the Tools page has for an agent: one that is on this Mac and has none of the tools, and one that is not here.
fn tools_here(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) {
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.tools = vec![
                ToolEntry { agent: mcp_setup::Agent::Claude, here: true, standing: mcp_setup::Standing::Absent },
                ToolEntry { agent: mcp_setup::Agent::Codex, here: false, standing: mcp_setup::Standing::Absent },
            ];
            cx.notify();
        })
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn the_tools_switch_has_one_name_and_its_section_is_the_first_of_the_page(cx: &mut TestAppContext) {
    let name = mcp_setup::TOOLS_FOR_THREADS;
    let (_guard, handle, view) = settings_window(cx, Page::Tools, &Config::default());
    tools_here(cx, handle, &view);

    // The row of the page, the search's copy of it and the line that `cursio mcp config` prints read the one constant...
    assert!(rows_of(cx, handle, &view, Page::Tools).iter().any(|(title, _)| *title == name), "the page has no row called {name:?}");
    let table = cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.searchable_of(Page::Tools))).expect("the window is open");
    assert!(table.iter().any(|(title, ..)| *title == name), "the search does not know {name:?}");
    assert!(mcp_setup::about_threads().contains(&format!("\"{name}\"")), "{}", mcp_setup::about_threads());
    // ...and no place of the settings calls it what it was called.
    for page in Page::ALL {
        let known = cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.searchable_of(page))).expect("the window is open");
        assert!(known.iter().all(|(title, detail, ..)| !title.contains("In Cursio") && !detail.contains("In Cursio")), "{page:?}: {known:?}");
    }
    // Its section opens the page: the heading over it is above the ones that used to stand before it.
    let boxes = drawn(cx, handle);
    let (body, first) = (boxes.at("settings-body"), boxes.at("settings-header-give-agents-tools"));
    assert!(first.y - body.y < 24.0, "the section is {} points down the page", first.y - body.y);
    assert!(first.y < boxes.at("settings-header-show-an-agent-something").y && first.y < boxes.at("settings-header-limits").y);
    assert!(boxes.has("chat-tools") && boxes.at("chat-tools").y < body.bottom(), "the switch is on the first screen of the page");

    // A person who knows it from the Welcome ("Cockpit tools") finds it by that word, and by its own name first.
    for typed in [name, "cockpit"] {
        let found = search_titles(cx, handle, &view, typed);
        assert_eq!(found.first(), Some(&(Page::Tools, name)), "{typed:?} finds {found:?}");
    }
}

/// The rows a search for `typed` lists, as page and title, the best first.
fn search_titles(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, typed: &str) -> Vec<(Page, &'static str)> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.search.update(cx, |field, cx| field.clear(window, cx));
            view.type_search(typed, window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
    cx.update(|cx| view.read(cx).results_shown.iter().map(|(page, title, _)| (*page, *title)).collect())
}

#[gpui_kit::test]
fn the_card_that_lists_the_agents_has_its_heading_over_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Tools, &Config::default());
    tools_here(cx, handle, &view);
    let boxes = drawn(cx, handle);
    let (header, give) = (boxes.at("settings-header-which-agents-have-the-tools"), boxes.at("tools-give-claude-code"));
    // The words are over the first line of the card, and are the card's: the "Give" under them is theirs.
    assert!(header.bottom() <= give.y, "{header:?} is not over {give:?}");
    assert!(give.y - header.bottom() < 120.0, "the heading is far from its card: {header:?} {give:?}");
    // The line about when an agent finds the tools is a note under the card (P3-15 of the third audit), and no heading over nothing.
    assert!(!boxes.has("settings-header-how-an-agent-knows"), "the heading that had no card under it is gone");
    assert!(boxes.at("tools-restart-note").y >= give.bottom(), "the note is under the card");
}

#[gpui_kit::test]
fn a_bare_word_that_was_found_through_its_card_says_the_card(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    // "font" is the card's word: "Size", "Family", "Weight", "Ligatures" and "Line height" were found by it and say nothing of it
    // themselves; "Fallback fonts" and "Font preview" say their own.
    let found = cx.update(|cx| view.read(cx).found_rows("font"));
    let card = |title: &str| found.iter().find(|hit| hit.page == Page::Terminal && hit.title == title).map(|hit| hit.card);
    for bare in ["Family", "Size", "Line height", "Ligatures", "Weight"] {
        assert_eq!(card(bare), Some(Some("Terminal font")), "{bare}");
    }
    for named in ["Fallback fonts", "Font preview"] {
        assert_eq!(card(named), Some(None), "{named} says what it is");
    }
    // There is no other "size" to tell apart: the pane's text size is a row of the Terminal page alone since the one place for fonts
    // (`fix2_terminal_policy`), and the Appearance page has no row of its own for it.
    let titles: Vec<_> = found.iter().map(|hit| (hit.page, hit.title)).collect();
    assert!(!titles.iter().any(|&(page, title)| page == Page::Appearance && title == "Pane text size"), "{titles:?}");

    // The word on the screen is the card's name, beside the bare word and not in a line of its own.
    let listed = search_titles(cx, handle, &view, "font");
    let boxes = drawn(cx, handle);
    for (at, (page, title)) in listed.iter().enumerate() {
        let said = boxes.has(&format!("settings-result-{at}-card"));
        let bare = *page == Page::Terminal && ["Family", "Size", "Line height", "Ligatures", "Weight"].contains(title);
        assert_eq!(said, bare, "{page:?} {title}: the card is {}said", if said { "" } else { "not " });
        if bare {
            let (line, word) = (boxes.at(&format!("settings-result-{at}")), boxes.at(&format!("settings-result-{at}-card")));
            assert!(word.y >= line.y && word.bottom() <= line.bottom() + 0.5, "{title}: {word:?} is not in its row {line:?}");
        }
    }
}

#[gpui_kit::test]
fn a_bare_word_that_was_looked_for_by_its_own_letters_says_no_card(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    // The title is the answer to "size": nothing is added to it.
    let found = cx.update(|cx| view.read(cx).found_rows("size"));
    let size = found.iter().find(|hit| hit.page == Page::Terminal && hit.title == "Size").expect("Size is found by its name");
    assert!(size.card.is_none() && !size.marks.is_empty(), "{:?}", size.marks);
}

#[gpui_kit::test]
fn the_cards_that_are_named_in_a_result_are_the_headings_the_rows_stand_under(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let mut stale = Vec::new();
    for (page, card, titles) in result_cards::BARE_ROWS {
        let under: Vec<(&'static str, Option<&'static str>)> = cx
            .update_window(handle, |_, window, cx| {
                view.update(cx, |view, cx| {
                    let mut heading = None;
                    let mut rows = Vec::new();
                    for item in view.items(*page, window, cx) {
                        match item {
                            Item::Heading(text) => heading = Some(text),
                            Item::Break => heading = None,
                            Item::Row(row) => rows.push((row.title, heading)),
                            Item::Block { label, .. } | Item::Card { label, .. } => rows.push((label, heading)),
                            _ => {}
                        }
                    }
                    rows
                })
            })
            .expect("the window is open");
        for title in *titles {
            match under.iter().find(|(row, _)| row == title) {
                Some((_, Some(heading))) if heading == card => {}
                other => stale.push(format!("{page:?}: {title:?} is meant to stand under {card:?} and is {other:?}")),
            }
            assert_eq!(result_cards::card_of(*page, title), Some(*card));
        }
    }
    assert!(stale.is_empty(), "{}", stale.join("\n"));
}
