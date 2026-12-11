//! What the Settings pages say and where they draw it, as the second audit found it wrong: a row with no line, a card with no
//! heading, a result that does not say its card, a suggestion that does not look pressed, a link that looks like a page. One test
//! for each promise, named for it.

use super::*;

/// The rows of a page as it builds them: the title of each and the line under it (empty when it has none).
fn rows_of(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, page: Page) -> Vec<(&'static str, String)> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            // A row behind a fold `More` is a row of the page too.
            fn flat(items: &[Item], into: &mut Vec<(&'static str, String)>) {
                for item in items {
                    match item {
                        Item::Row(row) => into.push((row.title, row.detail.as_ref().map(|(text, _)| text.to_string()).unwrap_or_default())),
                        Item::Advanced(more) => flat(&more.items, into),
                        _ => {}
                    }
                }
            }
            let mut rows = Vec::new();
            flat(&view.items(page, window, cx), &mut rows);
            rows
        })
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn the_row_that_presses_return_after_dictation_says_what_it_is_for(cx: &mut TestAppContext) {
    let config = Config::parse("[voice]\nenabled = true\n").expect("valid config");
    let (_guard, handle, view) = settings_window(cx, Page::Dictation, &config);
    let rows = rows_of(cx, handle, &view, Page::Dictation);
    let row = rows.iter().find(|(title, _)| *title == "Send with Return").unwrap_or_else(|| panic!("no such row in {rows:?}"));
    assert_eq!(row.1, page_words::SENDS_AT_ONCE, "the row has no line under it");
    // The search says the same line: it reads the table, and the table is kept equal to the page.
    let table = cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.searchable_of(Page::Dictation))).expect("the window is open");
    assert!(
        table.iter().any(|(title, detail, ..)| *title == "Send with Return" && detail == page_words::SENDS_AT_ONCE),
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
        // MENDED to the new fact (build172, C6): Customize has no chip in the row of pages (it is a sheet of its own), so another page is the open one.
        let (_guard, handle, _view) = settings_window(cx, Page::Tools, &Config::default());
        let boxes = narrow(cx, handle, width, 800.0);
        let chips: Vec<Spot> = Page::listed_pages().iter().map(|page| boxes.at(&format!("page-{}", page.name()))).collect();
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
                ToolEntry { agent: welcome::Agent::Claude, here: true, standing: mcp_setup::Standing::Absent },
                ToolEntry { agent: welcome::Agent::Codex, here: false, standing: mcp_setup::Standing::Absent },
            ];
            cx.notify();
        })
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn the_tools_switch_has_one_name_and_its_row_is_the_first_of_the_list_on_the_first_screen(cx: &mut TestAppContext) {
    let name = mcp_setup::TOOLS_FOR_THREADS;
    let (_guard, handle, view) = settings_window(cx, Page::Tools, &Config::default());
    tools_here(cx, handle, &view);

    // the calm Tools page (build6_settings_pages2): the switch is the first row of the card that lists who has the tools, and not a row of the
    // page's own, so the card is what the search lists (its words have the row's name); the row, the line that `cursio mcp config` prints and
    // the words of the card read the one constant (`tests/tools_calm.rs` keeps the words true to it).
    let has_the_card = cx
        .update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.items(Page::Tools, window, cx).iter().any(|item| matches!(item, Item::Card { label, .. } if *label == page_words::AGENTS_WITH_THE_TOOLS))
            })
        })
        .expect("the window is open");
    assert!(has_the_card, "the page has the card of the list");
    assert!(mcp_setup::about_threads().contains(&format!("\"{name}\"")), "{}", mcp_setup::about_threads());
    // ...and no place of the settings calls it what it was called.
    for page in Page::ALL {
        let known = cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.searchable_of(page))).expect("the window is open");
        assert!(
            known.iter().all(|(title, detail, ..)| !title.contains("In Cursio") && !detail.contains("In Cursio") && !title.contains("Tools for Threads")),
            "{page:?}: {known:?}"
        );
    }
    // Its row opens the list: it is above the first agent, under the three levels, and the switch is on the first screen of the page.
    let boxes = drawn(cx, handle);
    let (body, threads, first_agent) = (boxes.at("settings-body"), boxes.at("tools-row-threads"), boxes.at("tools-row-claude-code"));
    assert!(threads.y < first_agent.y && boxes.at("tools-set-also-the-screen").bottom() <= threads.y, "{threads:?} {first_agent:?}");
    assert!(boxes.has("chat-tools") && boxes.at("chat-tools").y < body.bottom(), "the switch is on the first screen of the page");
    assert!(boxes.at("chat-tools").y >= threads.y && boxes.at("chat-tools").bottom() <= threads.bottom(), "the switch is in its row");

    // A person who knows it from the Welcome ("Cockpit tools") finds it by that word, and by its own name first: the card that holds it.
    for typed in [name, "cockpit"] {
        let found = search_titles(cx, handle, &view, typed);
        assert_eq!(found.first(), Some(&(Page::Tools, page_words::AGENTS_WITH_THE_TOOLS)), "{typed:?} finds {found:?}");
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
fn the_card_that_lists_the_agents_has_no_heading_over_it_and_its_note_is_under_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Tools, &Config::default());
    tools_here(cx, handle, &view);
    let boxes = drawn(cx, handle);
    // the calm Tools page (build6_settings_pages2): one sentence stands over the two lists and says what to do with them, so no word is
    // drawn over either of them (the card's words were `Which agents have the tools`; a search lists it as the Threads and each agent now).
    // Mended to the new fact (b3783): the browser's rows are a card of their own under the two lists, with a head of its own; no word is over either list of agents.
    let headings: Vec<&str> = boxes.0.keys().filter(|name| name.starts_with("settings-header-")).map(|name| name.as_str()).collect();
    assert_eq!(headings, ["settings-header-browser"], "no word over either list, and the head of the browser's card: {headings:?}");
    let give = boxes.at("tools-give-claude-code");
    // The line about when an agent finds the tools is a note under the card (P3-15 of the third audit), and no heading over nothing.
    assert!(boxes.at("tools-restart-note").y >= give.bottom(), "the note is under the card");
}

#[gpui_kit::test]
fn a_bare_word_that_was_found_through_its_card_says_the_card(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    // "font" is the card's word: "Ligatures" and "Line height" are found by it and say nothing of it
    // (MENDED to the new fact, his A1163d, rule 8: the row of the weight is `Stroke weight` and stands in `Spacing and weight`, where it says its own).
    // themselves; "Fallback fonts" and "Font preview" say their own.
    let found = cx.update(|cx| view.read(cx).found_rows("font"));
    let card = |title: &str| found.iter().find(|hit| hit.page == Page::Terminal && hit.title == title).map(|hit| hit.card);
    for bare in ["Line height", "Ligatures"] {
        assert_eq!(card(bare), Some(Some("Terminal font")), "{bare}");
    }
    for named in ["Fallback fonts", "Font preview", "Stroke weight"] {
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
        let bare = *page == Page::Terminal && ["Line height", "Ligatures"].contains(title);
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
